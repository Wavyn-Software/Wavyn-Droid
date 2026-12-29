//! Orders to Android with adb, through a server of its own: the one of the user, if there is one, is not touched.

use crate::i18n::tr;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::process::Child;

use super::machine::{self, Job, Machine, directory};

const SECOND: Duration = Duration::from_secs(1);

fn program() -> PathBuf {
    directory().join("adb").join("adb.exe")
}

/// The key of this computer, that Android trusts (prepare.rs); the public one is next to it.
pub fn key() -> PathBuf {
    directory().join("adbkey")
}

pub async fn create_key() -> anyhow::Result<()> {
    if key().is_file() && key().with_extension("pub").is_file() {
        return Ok(());
    }
    let output = machine::command(&program())
        .arg("keygen")
        .arg(key())
        .output()
        .await?;
    anyhow::ensure!(
        output.status.success(),
        "adb: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(())
}

pub struct Adb {
    port: String,
    device: String,
    /// It ends with this.
    _server: Child,
}

impl Adb {
    pub fn start(job: &Job, device_port: u16) -> anyhow::Result<Self> {
        let port = machine::free_port()?.to_string();
        let server = machine::command(&program())
            .env("ADB_VENDOR_KEYS", key())
            .args(["-P", &port, "nodaemon", "server"])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        job.add(&server)?;
        Ok(Self {
            port,
            device: format!("127.0.0.1:{device_port}"),
            _server: server,
        })
    }

    async fn run(&self, arguments: &[&OsStr], limit: Duration) -> anyhow::Result<String> {
        let output = machine::command(&program())
            .args(["-P", &self.port, "-s", &self.device])
            .args(arguments)
            .output();
        let output = tokio::time::timeout(limit, output)
            .await
            .map_err(|_| anyhow::anyhow!(tr!("droid.desktop.android.notResponding")))??;
        let text = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if !output.status.success() {
            let error = String::from_utf8_lossy(&output.stderr);
            anyhow::bail!("{}", format!("{text} {}", error.trim()).trim());
        }
        Ok(text)
    }

    async fn quick(&self, arguments: &[&str]) -> anyhow::Result<String> {
        let arguments: Vec<&OsStr> = arguments.iter().map(OsStr::new).collect();
        self.run(&arguments, 5 * SECOND).await
    }

    pub async fn shell(&self, command: &str) -> anyhow::Result<String> {
        self.run(&["shell".as_ref(), command.as_ref()], 30 * SECOND)
            .await
    }

    /// Waits until a command answers what is expected.
    pub async fn wait(
        &self,
        machine: &Machine,
        limit: Duration,
        command: &str,
        expected: &str,
    ) -> anyhow::Result<()> {
        let started = Instant::now();
        let mut last = String::new();
        let mut failures = 0;
        loop {
            machine.check().await?;
            anyhow::ensure!(
                started.elapsed() < limit,
                "{} {last}",
                tr!("droid.desktop.android.tooSlow")
            );
            let _ = self.quick(&["connect", &self.device]).await;
            match self.quick(&["shell", command]).await {
                Ok(value) if value == expected => return Ok(()),
                Ok(_) => {}
                Err(e) => {
                    let reason = e.to_string();
                    if reason != last {
                        tracing::info!("[Android] {reason}");
                        last.clone_from(&reason);
                    }
                    // It needs a few seconds to introduce itself; if the connection was made too early, it never does
                    failures += 1;
                    if failures % 6 == 0 {
                        let _ = self.quick(&["disconnect", &self.device]).await;
                    }
                }
            }
            tokio::time::sleep(SECOND).await;
        }
    }

    pub async fn install(&self, files: &[PathBuf]) -> anyhow::Result<()> {
        let mut arguments: Vec<OsString> = vec!["install-multiple".into(), "-r".into()];
        arguments.extend(files.iter().map(|file| file.clone().into_os_string()));
        let arguments: Vec<&OsStr> = arguments.iter().map(OsString::as_os_str).collect();
        self.run(&arguments, 300 * SECOND).await.map(|_| ())
    }

    pub async fn push(&self, file: &Path, to: &str) -> anyhow::Result<()> {
        self.run(
            &["push".as_ref(), file.as_os_str(), to.as_ref()],
            600 * SECOND,
        )
        .await
        .map(|_| ())
    }

    pub async fn uninstall(&self, package: &str) -> anyhow::Result<()> {
        self.run(&["uninstall".as_ref(), package.as_ref()], 60 * SECOND)
            .await
            .map(|_| ())
    }
}
