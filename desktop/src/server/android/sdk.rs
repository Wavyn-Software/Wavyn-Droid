//! The Android SDK: the one of Android Studio if this computer has it with its emulator, or one of the app
//! (%LOCALAPPDATA%\Wavyn-Droid\Sdk). Its packages are downloaded from the repository of Google, checked and unpacked, once
//! the user has accepted their licenses.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};

use anyhow::Context;
use futures_util::StreamExt;
use serde::Serialize;
use sha1::{Digest, Sha1};
use tokio::io::AsyncWriteExt;

use super::catalog::{self, Catalog, EMULATOR, PLATFORM_TOOLS, Package, hex};
use super::system;
use crate::server::http;
use crate::winsys::CREATE_NO_WINDOW;

/// How much a package grows unpacked, with the download still there (an image of 700 MB takes around 2.5 GB).
const UNPACKED_FACTOR: u64 = 5;

pub fn root() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").map(PathBuf::from);
    [
        std::env::var_os("ANDROID_HOME").map(PathBuf::from),
        std::env::var_os("ANDROID_SDK_ROOT").map(PathBuf::from),
        local.map(|l| l.join("Android").join("Sdk")),
    ]
    .into_iter()
    .flatten()
    .find(|sdk| sdk.join("emulator").join("emulator.exe").is_file())
    .unwrap_or_else(|| super::directory().join("Sdk"))
}

pub fn emulator_exe() -> PathBuf {
    root().join("emulator").join("emulator.exe")
}

pub fn adb_exe() -> PathBuf {
    root().join("platform-tools").join("adb.exe")
}

/// The folder of a package: its path, with a folder for each part.
fn package_folder(root: &Path, path: &str) -> PathBuf {
    path.split(';')
        .fold(root.to_path_buf(), |p, part| p.join(part))
}

/// The version installed of a package (Pkg.Revision of its source.properties).
fn installed_revision(root: &Path, path: &str) -> Option<String> {
    let text =
        std::fs::read_to_string(package_folder(root, path).join("source.properties")).ok()?;
    text.lines()
        .find_map(|line| line.trim().strip_prefix("Pkg.Revision"))
        .map(|value| value.trim_start_matches([' ', '=']).trim().to_string())
}

pub fn revision(path: &str) -> Option<String> {
    installed_revision(&root(), path)
}

pub fn has_image(path: &str) -> bool {
    catalog::parse_image(path).is_some() && revision(path).is_some()
}

// ── The installation ─────────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Idle,
    Downloading,
    Unpacking,
    Error,
}

#[derive(Clone, Default, Serialize)]
pub struct Install {
    pub status: Status,
    /// The package being installed.
    pub package: Option<String>,
    /// In bytes, of everything that is being installed.
    pub downloaded: u64,
    pub total: u64,
    pub error: Option<String>,
}

static INSTALL: Mutex<Option<Install>> = Mutex::new(None);
static CANCEL: AtomicBool = AtomicBool::new(false);

fn update(change: impl FnOnce(&mut Install)) {
    change(
        INSTALL
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get_or_insert_default(),
    );
}

pub fn install_state() -> Install {
    INSTALL
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .clone()
        .unwrap_or_default()
}

pub fn installing() -> bool {
    matches!(
        install_state().status,
        Status::Downloading | Status::Unpacking
    )
}

pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}

/// The packages missing to use an image: adb, the emulator and the image itself.
pub fn missing<'a>(catalog: &'a Catalog, image: &str) -> anyhow::Result<Vec<&'a Package>> {
    anyhow::ensure!(
        catalog::parse_image(image).is_some(),
        "Esa versión de Android no es válida."
    );
    let root = root();
    [PLATFORM_TOOLS, EMULATOR, image]
        .into_iter()
        .filter(|path| installed_revision(&root, path).is_none())
        .map(|path| catalog.package(path))
        .collect()
}

/// Installs in the background what an image needs. `accepted` has the hash of the text of each license the user accepted.
pub async fn install(image: &str, accepted: &HashMap<String, String>) -> anyhow::Result<()> {
    let catalog = catalog::get().await?;
    let packages: Vec<Package> = missing(&catalog, image)?.into_iter().cloned().collect();
    let root = root();
    let licenses = root.join("licenses");
    for package in &packages {
        let license = catalog
            .licenses
            .get(&package.license)
            .context("Falta la licencia de un paquete en el repositorio de Android.")?;
        anyhow::ensure!(
            accepted.get(&license.id) == Some(&license.hash),
            "Hay que aceptar la licencia de Google para descargar Android."
        );
    }
    std::fs::create_dir_all(&licenses)?;
    // The emulator only takes a folder for an SDK if it has this one
    std::fs::create_dir_all(root.join("platforms"))?;

    let total: u64 = packages.iter().map(|p| p.size).sum();
    if let Some(free) = system::free_disk(&root) {
        let needed = total * UNPACKED_FACTOR;
        anyhow::ensure!(
            free > needed,
            "No hay espacio en el disco: hacen falta {} GB y quedan {} GB.",
            needed.div_ceil(1 << 30),
            free >> 30
        );
    }

    {
        let mut state = INSTALL.lock().unwrap_or_else(|e| e.into_inner());
        if state
            .as_ref()
            .is_some_and(|s| matches!(s.status, Status::Downloading | Status::Unpacking))
        {
            anyhow::bail!("Ya hay una instalación en marcha.");
        }
        *state = Some(Install {
            status: Status::Downloading,
            total,
            ..Install::default()
        });
        CANCEL.store(false, Ordering::SeqCst);
    }
    for (id, hash) in accepted {
        if catalog.licenses.get(id).is_some_and(|l| l.hash == *hash) {
            std::fs::write(licenses.join(id), format!("\n{hash}"))?;
        }
    }

    tokio::spawn(async move {
        for package in &packages {
            if let Err(e) = install_package(&root, package).await {
                if CANCEL.load(Ordering::SeqCst) {
                    tracing::info!("[Android] Instalación cancelada.");
                    update(|s| *s = Install::default());
                } else {
                    tracing::error!("[Android] {}: {e:#}", package.path);
                    update(|s| {
                        s.status = Status::Error;
                        s.error = Some(format!("{e:#}"));
                    });
                }
                return;
            }
            tracing::info!("[Android] Instalado {} {}", package.path, package.revision);
        }
        update(|s| *s = Install::default());
    });
    Ok(())
}

/// Downloads a package, checks it and leaves it in its folder: whole or not at all.
async fn install_package(root: &Path, package: &Package) -> anyhow::Result<()> {
    let work = root.join(".wavyn-temp");
    let _ = tokio::fs::remove_dir_all(&work).await;
    tokio::fs::create_dir_all(&work).await?;
    let result = async {
        let archive = work.join("package.zip");
        update(|s| {
            s.status = Status::Downloading;
            s.package = Some(package.path.clone());
        });
        download(package, &archive).await?;
        update(|s| s.status = Status::Unpacking);
        unpack(&archive, &work.join("files")).await?;
        anyhow::ensure!(!CANCEL.load(Ordering::SeqCst), "Cancelada.");

        // Every package has a single folder inside
        let inside = std::fs::read_dir(work.join("files"))?
            .filter_map(Result::ok)
            .map(|entry| entry.path())
            .find(|path| path.join("source.properties").is_file())
            .context("El paquete descargado no tiene el contenido esperado.")?;
        let target = package_folder(root, &package.path);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        if target.exists() {
            // Without its version it isn't an installed package: the remains of another installation
            std::fs::remove_dir_all(&target)?;
        }
        std::fs::rename(&inside, &target).context("No se pudo guardar el paquete")?;
        Ok(())
    }
    .await;
    let _ = tokio::fs::remove_dir_all(&work).await;
    result
}

async fn download(package: &Package, target: &Path) -> anyhow::Result<()> {
    let response = http()
        .get(&package.url)
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .context("No se pudo descargar")?;
    let mut file = tokio::fs::File::create(target).await?;
    let mut hasher = Sha1::new();
    let mut size = 0u64;
    let mut body = response.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.context("Se ha cortado la descarga")?;
        anyhow::ensure!(!CANCEL.load(Ordering::SeqCst), "Cancelada.");
        size += chunk.len() as u64;
        anyhow::ensure!(
            size <= package.size,
            "La descarga es más grande de lo esperado."
        );
        hasher.update(&chunk);
        file.write_all(&chunk).await?;
        update(|s| s.downloaded += chunk.len() as u64);
    }
    file.flush().await?;
    anyhow::ensure!(
        size == package.size && hex(&hasher.finalize()) == package.sha1,
        "El archivo descargado está dañado (no coincide su SHA-1). Vuelve a intentarlo."
    );
    Ok(())
}

/// With the tar of Windows (10 1803 or newer), which reads zip files and never writes out of the folder.
async fn unpack(archive: &Path, folder: &Path) -> anyhow::Result<()> {
    tokio::fs::create_dir_all(folder).await?;
    let system = std::env::var_os("SystemRoot").unwrap_or_else(|| r"C:\Windows".into());
    let output = tokio::process::Command::new(PathBuf::from(system).join(r"System32\tar.exe"))
        .arg("-xf")
        .arg(archive)
        .arg("-C")
        .arg(folder)
        .creation_flags(CREATE_NO_WINDOW)
        .kill_on_drop(true)
        .output()
        .await?;
    anyhow::ensure!(
        output.status.success(),
        "No se pudo descomprimir: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A package served on this computer: installed when its checksum matches, and nothing left when it doesn't.
    #[tokio::test]
    async fn a_package_is_installed_whole_or_not_at_all() {
        let root = std::env::temp_dir().join(format!("wavyn-sdk-{}", uuid::Uuid::new_v4()));
        let source = root.join("source").join("x86_64");
        std::fs::create_dir_all(&source).unwrap();
        std::fs::write(source.join("source.properties"), "Pkg.Revision = 4\n").unwrap();
        let zip = root.join("image.zip");
        let made = std::process::Command::new(r"C:\Windows\System32\tar.exe")
            .args(["-a", "-cf"])
            .arg(&zip)
            .arg("-C")
            .arg(root.join("source"))
            .arg("x86_64")
            .status()
            .unwrap();
        assert!(made.success());
        let bytes = std::fs::read(&zip).unwrap();

        let listener = tokio::net::TcpListener::bind(("127.0.0.1", 0))
            .await
            .unwrap();
        let url = format!("http://{}/image.zip", listener.local_addr().unwrap());
        let served = bytes.clone();
        let router = axum::Router::new().route(
            "/image.zip",
            axum::routing::get(move || std::future::ready(served.clone())),
        );
        tokio::spawn(async move { axum::serve(listener, router).await });

        let path = "system-images;android-34;default;x86_64";
        let mut package = Package {
            path: path.into(),
            revision: "4".into(),
            size: bytes.len() as u64,
            sha1: "0".repeat(40),
            url,
            license: "lic".into(),
        };
        let sdk = root.join("sdk");
        assert!(install_package(&sdk, &package).await.is_err());
        assert_eq!(installed_revision(&sdk, path), None);
        assert!(!sdk.join(".wavyn-temp").exists());

        package.sha1 = hex(&Sha1::digest(&bytes));
        install_package(&sdk, &package).await.unwrap();
        assert_eq!(installed_revision(&sdk, path).as_deref(), Some("4"));
        assert!(!sdk.join(".wavyn-temp").exists());
        std::fs::remove_dir_all(&root).unwrap();
    }
}
