//! The blocker of advertising of the window: uBlock Origin Lite (GPL-3.0, https://github.com/uBlockOrigin/uBOL-home), as
//! its authors publish it. It isn't in the installer: it is downloaded once, this version and no other.

use crate::i18n::tr;
use std::io::Cursor;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use sha2::{Digest, Sha256};

use super::{files, http, paths};

const VERSION: &str = "2026.1228.1533";
const SHA256: &str = "969748b7199b13b7a43cc693fccf38b585e4335fa04cd02c13b48fdeadafdba9";

/// Always the same one: WebView2 tells the extensions apart by their folder.
fn folder() -> PathBuf {
    paths::local().join("Extensions").join("uBOLite")
}

fn version(folder: &Path) -> Option<String> {
    let manifest = std::fs::read(folder.join("manifest.json")).ok()?;
    let manifest: serde_json::Value = serde_json::from_slice(&manifest).ok()?;
    Some(manifest.get("version")?.as_str()?.to_string())
}

/// Its folder, downloading it if it is missing or old.
pub async fn prepare() -> anyhow::Result<PathBuf> {
    let folder = folder();
    let found = version(&folder);
    if found.as_deref() == Some(VERSION) {
        return Ok(folder);
    }
    match download(&folder).await {
        // The one there was still works
        Err(e) if found.is_some() && folder.is_dir() => {
            tracing::warn!("[Publicidad] No se puede actualizar el bloqueador: {e:#}");
            Ok(folder)
        }
        result => result.map(|()| folder),
    }
}

async fn download(folder: &Path) -> anyhow::Result<()> {
    let url = format!(
        "https://github.com/uBlockOrigin/uBOL-home/releases/download/{VERSION}/uBOLite_{VERSION}.edge.zip"
    );
    let data = http()
        .get(url)
        .timeout(Duration::from_secs(300))
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    anyhow::ensure!(
        files::hex(&Sha256::digest(&data)) == SHA256,
        tr!("droid.desktop.adblock.damaged")
    );
    let folder = folder.to_path_buf();
    tokio::task::spawn_blocking(move || {
        let new = folder.with_extension("new");
        let _ = std::fs::remove_dir_all(&new);
        std::fs::create_dir_all(&new)?;
        zip::ZipArchive::new(Cursor::new(data))?.extract(&new)?;
        if folder.exists() {
            std::fs::remove_dir_all(&folder).context(tr!("droid.desktop.adblock.inUse"))?;
        }
        std::fs::rename(&new, &folder)?;
        tracing::info!("[Publicidad] Bloqueador {VERSION} descargado.");
        Ok(())
    })
    .await?
}
