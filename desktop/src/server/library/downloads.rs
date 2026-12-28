//! The downloads of apps of the catalog: one at a time, checked, and into the library.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use anyhow::Context;
use futures_util::StreamExt;
use serde::Serialize;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use super::import::{self, Incoming};
use super::store;
use crate::server::android::catalog::hex;
use crate::server::fdroid::{catalog, index};
use crate::server::http;

/// Without anything arriving for this long, the download has been cut.
const STALLED: Duration = Duration::from_secs(60);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Status {
    Waiting,
    Downloading,
    Importing,
    Done,
    Error,
}

#[derive(Clone, Debug, Serialize)]
pub struct Download {
    pub package: String,
    pub name: String,
    pub version_name: String,
    pub status: Status,
    pub downloaded: u64,
    pub total: u64,
    pub error: Option<String>,
    #[serde(skip)]
    version: catalog::Version,
}

/// The ones that have finished stay until the next one is added.
static QUEUE: Mutex<VecDeque<Download>> = Mutex::new(VecDeque::new());
static CANCEL: AtomicBool = AtomicBool::new(false);
/// Whether `work` is running. Only changed with the queue locked.
static WORKING: AtomicBool = AtomicBool::new(false);

fn queue() -> std::sync::MutexGuard<'static, VecDeque<Download>> {
    QUEUE.lock().unwrap_or_else(|e| e.into_inner())
}

fn finished(status: Status) -> bool {
    matches!(status, Status::Done | Status::Error)
}

pub fn all() -> Vec<Download> {
    queue().iter().cloned().collect()
}

fn change(package: &str, change: impl FnOnce(&mut Download)) {
    if let Some(download) = queue().iter_mut().find(|d| d.package == package) {
        change(download);
    }
}

/// Adds the newest version of an app of the catalog to the queue.
pub fn add(package: &str) -> anyhow::Result<()> {
    let current = store::find(package)?;
    let version = catalog::version(package, current.as_ref().map(|a| a.certificate.as_str()))?
        .context("No hay ninguna versión de esa aplicación para este equipo.")?;
    if let Some(current) = &current {
        anyhow::ensure!(
            version.version_code > current.version_code,
            "«{}» ya está al día.",
            current.name
        );
    }
    let name = catalog::name(package)?.unwrap_or_else(|| package.to_string());
    let mut queue = queue();
    if queue
        .iter()
        .any(|d| d.package == package && !finished(d.status))
    {
        return Ok(());
    }
    if queue.iter().all(|d| finished(d.status)) {
        queue.clear();
    }
    queue.retain(|d| d.package != package);
    queue.push_back(Download {
        package: package.to_string(),
        name,
        version_name: version.version_name.clone(),
        status: Status::Waiting,
        downloaded: 0,
        total: version.size,
        error: None,
        version,
    });
    if !WORKING.swap(true, Ordering::SeqCst) {
        tokio::spawn(work());
    }
    Ok(())
}

pub fn cancel(package: &str) {
    let mut queue = queue();
    match queue.iter().find(|d| d.package == package) {
        Some(download) if download.status == Status::Downloading => {
            CANCEL.store(true, Ordering::SeqCst)
        }
        // It is about to end
        Some(download) if download.status == Status::Importing => {}
        _ => queue.retain(|d| d.package != package),
    }
}

/// Until there are none left. A new one starts it again.
async fn work() {
    loop {
        let next = {
            let mut queue = queue();
            CANCEL.store(false, Ordering::SeqCst);
            queue
                .iter_mut()
                .find(|d| d.status == Status::Waiting)
                .map(|download| {
                    download.status = Status::Downloading;
                    download.clone()
                })
                .or_else(|| {
                    WORKING.store(false, Ordering::SeqCst);
                    None
                })
        };
        let Some(next) = next else {
            return;
        };
        let result = tokio::select! {
            result = run(&next) => result,
            () = cancelled() => Err(anyhow::anyhow!("Cancelada.")),
        };
        if CANCEL.load(Ordering::SeqCst) && result.is_err() {
            queue().retain(|d| d.package != next.package);
            continue;
        }
        if let Err(e) = &result {
            tracing::warn!("[Descargas] {}: {e:#}", next.package);
        }
        change(&next.package, |d| match result {
            Ok(()) => d.status = Status::Done,
            Err(e) => {
                d.status = Status::Error;
                d.error = Some(format!("{e:#}"));
            }
        });
    }
}

/// Ends when the user cancels, whatever the download is waiting for.
async fn cancelled() {
    while !CANCEL.load(Ordering::SeqCst) {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
}

async fn run(download: &Download) -> anyhow::Result<()> {
    let incoming = Incoming::new()?;
    let mut result = Ok(());
    for source in index::sources() {
        result = fetch(download, &source, &incoming.file()).await;
        match &result {
            Ok(()) => break,
            Err(e) => tracing::warn!("[Descargas] {source}: {e:#}"),
        }
    }
    result?;
    change(&download.package, |d| d.status = Status::Importing);
    let (package, code) = (download.package.clone(), download.version.version_code);
    tokio::task::spawn_blocking(move || {
        import::import(&incoming, "fdroid", Some((&package, code)))
    })
    .await??;
    Ok(())
}

/// The file, whole and checked.
async fn fetch(download: &Download, source: &str, target: &Path) -> anyhow::Result<()> {
    let version = &download.version;
    let request = http().get(format!("{source}{}", version.file)).send();
    let response = tokio::time::timeout(STALLED, request)
        .await
        .context("El servidor no responde")?
        .and_then(reqwest::Response::error_for_status)
        .context("No se puede descargar")?;
    let mut file = tokio::fs::File::create(target).await?;
    let mut hash = Sha256::new();
    let mut size = 0;
    let mut body = response.bytes_stream();
    while let Some(chunk) = tokio::time::timeout(STALLED, body.next())
        .await
        .context("Se ha cortado la descarga")?
    {
        let chunk = chunk.context("Se ha cortado la descarga")?;
        size += chunk.len() as u64;
        anyhow::ensure!(size <= version.size, "La descarga está dañada.");
        hash.update(&chunk);
        file.write_all(&chunk).await?;
        change(&download.package, |d| d.downloaded = size);
    }
    file.flush().await?;
    anyhow::ensure!(
        hex(&hash.finalize()) == version.sha256,
        "La descarga está dañada (no coincide su SHA-256)."
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A file served on this computer: only the one that has the hash of the index is good.
    #[tokio::test]
    async fn only_the_right_file_is_accepted() {
        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let source = format!("http://{}", listener.local_addr().unwrap());
        let router = axum::Router::new()
            .route("/good.apk", axum::routing::get(|| async { "hello" }))
            .route("/other.apk", axum::routing::get(|| async { "hallo" }))
            .route("/long.apk", axum::routing::get(|| async { "hello!" }));
        tokio::spawn(async move { axum::serve(listener, router).await });

        let target = std::env::temp_dir().join(format!("wavyn-{}.apk", uuid::Uuid::new_v4()));
        for (file, good) in [
            ("/good.apk", true),
            ("/other.apk", false),
            ("/long.apk", false),
            ("/missing.apk", false),
        ] {
            let version = catalog::Version {
                version_code: 1,
                version_name: "1".into(),
                size: 5,
                architectures: Vec::new(),
                file: file.into(),
                sha256: "2cf24dba5fb0a30e26e83b2ac5b9e29e1b161e5c1fa7425e73043362938b9824".into(),
                warnings: Vec::new(),
                beta: false,
            };
            let download = Download {
                package: "org.example.app".into(),
                name: "Ejemplo".into(),
                version_name: "1".into(),
                status: Status::Downloading,
                downloaded: 0,
                total: 5,
                error: None,
                version,
            };
            let result = fetch(&download, &source, &target).await;
            assert_eq!(result.is_ok(), good, "{file}");
        }
        let _ = std::fs::remove_file(&target);
    }
}
