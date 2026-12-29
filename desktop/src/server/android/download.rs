//! What Android needs, that isn't in the installer (it is more than 1 GB): it is downloaded the first time an app is opened.
//! Always these files and no others, each from the page of its authors.

use crate::i18n::tr;
use std::fs::File;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::time::Duration;

use anyhow::Context;
use futures_util::StreamExt;
use sha2::{Digest, Sha256};
use tokio::io::AsyncWriteExt;

use crate::server::{files, http};

const RETRIES: u32 = 5;
/// Without receiving anything.
const STALLED: Duration = Duration::from_secs(30);

pub struct Package {
    pub url: &'static str,
    pub size: u64,
    pub sha256: &'static str,
}

/// QEMU (emulator/README.md).
pub const EMULATOR: Package = Package {
    url: "https://github.com/Wavyn-Software/Wavyn-Droid/releases/download/emulator-11.2.0-2/emulator.zip",
    size: 17_412_852,
    sha256: "0357f52a80e2551ec3fe1456c103a6a5bb8c571887767e00b9eb7313b78ecf28",
};

/// The orders to Android, as Google publishes them.
pub const ADB: Package = Package {
    url: "https://dl.google.com/android/repository/platform-tools_r37.0.3-win.zip",
    size: 8_188_601,
    sha256: "89d108360a3bf2924d3bea837239edaccc22fd6ff5befd3787c4348a9fe4f09d",
};

/// LineageOS for virtual machines (https://github.com/jqssun/android-lineage-qemu).
pub const ANDROID: Package = Package {
    url: "https://github.com/jqssun/android-lineage-qemu/releases/download/v2026.12.17/UTM-VM-lineage-24.0-20261217-jqssun-virtio_x86_64.zip",
    size: 1_204_614_752,
    sha256: "b15676f176ae75c6fd01bc187b1aec13fd55ff34ba79c9b2d13d684fd8883e4d",
};

/// Its recovery, that accepts orders: only for preparing it (prepare.rs).
pub const RECOVERY: Package = Package {
    url: "https://github.com/jqssun/android-lineage-qemu/releases/download/v2026.12.17/recovery_x86_64-userdebug.img",
    size: 45_891_584,
    sha256: "95e2397bc02eba8bd394801071e70ff480b1bf7ecf388a21e9f573dd1f152032",
};

impl Package {
    pub fn name(&self) -> &'static str {
        self.url.rsplit('/').next().unwrap_or_default()
    }

    /// Downloads it to a folder, or goes on with the download that was left halfway. `progress` receives the new bytes.
    pub async fn get(&self, folder: &Path, progress: &impl Fn(u64)) -> anyhow::Result<PathBuf> {
        tokio::fs::create_dir_all(folder).await?;
        let name = self.name();
        let (file, part) = (folder.join(name), folder.join(format!("{name}.part")));
        if !file.is_file() {
            let mut attempt = 0;
            let mut shown = 0;
            while let Err(e) = self.receive(&part, &mut shown, progress).await {
                attempt += 1;
                tracing::warn!("[Android] {name}: {e:#}");
                if attempt == RETRIES {
                    return Err(e.context(tr!("droid.desktop.download.failed")));
                }
                tokio::time::sleep(Duration::from_secs(2)).await;
            }
            tokio::fs::rename(&part, &file).await?;
        } else {
            progress(self.size);
        }
        let checked = file.clone();
        let hash = tokio::task::spawn_blocking(move || hash(&checked)).await??;
        if hash != self.sha256 {
            let _ = tokio::fs::remove_file(&file).await;
            anyhow::bail!(tr!("droid.desktop.download.damaged"));
        }
        Ok(file)
    }

    /// `shown`: the bytes `progress` already knows about.
    async fn receive(
        &self,
        part: &Path,
        shown: &mut u64,
        progress: &impl Fn(u64),
    ) -> anyhow::Result<()> {
        let mut show = |total: u64| {
            progress(total.saturating_sub(*shown));
            *shown = total.max(*shown);
        };
        let mut done = tokio::fs::metadata(part).await.map_or(0, |data| data.len());
        if done > self.size {
            tokio::fs::remove_file(part).await?;
            done = 0;
        }
        if done == self.size {
            show(done);
            return Ok(());
        }
        let mut request = http().get(self.url);
        if done > 0 {
            request = request.header("Range", format!("bytes={done}-"));
        }
        let response = tokio::time::timeout(STALLED, request.send())
            .await?
            .and_then(|response| response.error_for_status())?;
        let resumed = response.status() == reqwest::StatusCode::PARTIAL_CONTENT;
        if !resumed {
            done = 0;
        }
        let mut file = tokio::fs::OpenOptions::new()
            .create(true)
            .write(true)
            .append(resumed)
            .truncate(!resumed)
            .open(part)
            .await?;
        let mut body = response.bytes_stream();
        while let Some(chunk) = tokio::time::timeout(STALLED, body.next()).await? {
            let chunk = chunk?;
            done += chunk.len() as u64;
            anyhow::ensure!(done <= self.size, "{done} > {}", self.size);
            file.write_all(&chunk).await?;
            show(done);
        }
        file.flush().await?;
        anyhow::ensure!(done == self.size, "{done} < {}", self.size);
        Ok(())
    }
}

fn hash(path: &Path) -> anyhow::Result<String> {
    let mut file = File::open(path)?;
    let mut hash = Sha256::new();
    let mut buffer = vec![0; 1 << 20];
    loop {
        match file.read(&mut buffer)? {
            0 => return Ok(files::hex(&hash.finalize())),
            size => hash.update(&buffer[..size]),
        }
    }
}

/// Extracts the files that `wanted` gives a place to (its path in the zip → its path in `to`).
pub async fn extract(
    zip: PathBuf,
    to: PathBuf,
    wanted: fn(&str) -> Option<PathBuf>,
) -> anyhow::Result<()> {
    tokio::task::spawn_blocking(move || {
        let mut zip = zip::ZipArchive::new(std::io::BufReader::new(File::open(zip)?))?;
        for index in 0..zip.len() {
            let mut entry = zip.by_index(index)?;
            if !entry.is_file() || entry.enclosed_name().is_none() {
                continue;
            }
            let Some(place) = wanted(&entry.name()?.replace('\\', "/")) else {
                continue;
            };
            let place = to.join(place);
            std::fs::create_dir_all(place.parent().context("zip")?)?;
            std::io::copy(&mut entry, &mut File::create(place)?)?;
        }
        Ok(())
    })
    .await?
}
