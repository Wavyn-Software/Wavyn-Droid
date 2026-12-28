//! Orders to Android with adb, through a server of its own: the one of the user, if there is one, is not touched.

use crate::i18n::tr;
use std::ffi::{OsStr, OsString};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::{Duration, Instant};

use tokio::process::Child;

use super::machine::{self, Job, Machine};

const SECOND: Duration = Duration::from_secs(1);

pub struct Adb {
    port: String,
    device: String,
    /// It ends with this.
    _server: Child,
}

impl Adb {
    pub fn start(job: &Job, device_port: u16) -> anyhow::Result<Self> {
        let port = machine::free_port()?.to_string();
        let server = machine::command(&machine::program("adb.exe"))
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
        let output = machine::command(&machine::program("adb.exe"))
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

    /// Waits for Android to be ready to open apps.
    pub async fn wait(&self, machine: &Machine, limit: Duration) -> anyhow::Result<()> {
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
            match self.quick(&["shell", "getprop sys.boot_completed"]).await {
                Ok(value) if value == "1" => return Ok(()),
                Ok(_) => {}
                Err(e) => {
                    let reason = e.to_string();
                    if reason != last {
                        tracing::info!("[Android] {reason}");
                        last.clone_from(&reason);
                    }
                    let unauthorized = reason.contains("unauthorized");
                    if unauthorized {
                        accept(machine).await?;
                        tokio::time::sleep(SECOND).await;
                    }
                    // It needs a few seconds to introduce itself; if the connection was made too early, it never does
                    failures += 1;
                    if unauthorized || failures % 6 == 0 {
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

/// The first time, Android asks on its screen whether this computer can give it orders: «always» and «allow». The prepared
/// disk shows it always in the same place.
async fn accept(machine: &Machine) -> anyhow::Result<()> {
    machine.tap(390, 681).await?;
    machine.tap(849, 800).await
}
