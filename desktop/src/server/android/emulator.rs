//! The emulator running, without a window: starting it, knowing when Android is ready, noticing if it closes by itself
//! and stopping it. Only one at a time: each one takes gigabytes, and the computer is also streaming. adb uses a server
//! of its own (another port), so it doesn't disturb the one of Android Studio.

use std::path::PathBuf;
use std::process::Stdio;
use std::sync::Mutex;
use std::time::{Duration, Instant};

use anyhow::Context;
use serde::Serialize;
use tokio::process::{Child, Command};
use tokio::sync::watch;

use super::profiles::{self, Profile};
use super::{sdk, system};
use crate::winsys::CREATE_NO_WINDOW;

/// The console of the emulator; its adb is the next port. Away from the ones Android Studio uses first (5554...).
const PORT: u16 = 5580;
const ADB_SERVER_PORT: &str = "5038";
const BOOT_TIMEOUT: Duration = Duration::from_secs(5 * 60);
const STOP_TIMEOUT: Duration = Duration::from_secs(20);

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    Starting,
    Running,
    Stopping,
}

struct Running {
    profile: String,
    phase: Phase,
    stop: watch::Sender<bool>,
}

#[derive(Default)]
struct State {
    running: Option<Running>,
    /// Why the last one ended, if it wasn't asked to: the profile and the message.
    error: Option<(String, String)>,
}

static STATE: Mutex<State> = Mutex::new(State {
    running: None,
    error: None,
});

fn state() -> std::sync::MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

/// The phase of a profile (None: stopped) and why it stopped by itself the last time.
pub fn status(profile: &str) -> (Option<Phase>, Option<String>) {
    let state = state();
    (
        state
            .running
            .as_ref()
            .filter(|r| r.profile == profile)
            .map(|r| r.phase),
        state
            .error
            .as_ref()
            .filter(|(id, _)| id == profile)
            .map(|(_, message)| message.clone()),
    )
}

fn set_phase(phase: Phase) {
    if let Some(running) = state().running.as_mut() {
        running.phase = phase;
    }
}

fn command(program: PathBuf) -> Command {
    let root = sdk::root();
    let mut command = Command::new(program);
    command
        .env("ANDROID_HOME", &root)
        .env("ANDROID_SDK_ROOT", &root)
        .env("ANDROID_AVD_HOME", profiles::avd_home())
        .env("ANDROID_ADB_SERVER_PORT", ADB_SERVER_PORT)
        .stdin(Stdio::null())
        .creation_flags(CREATE_NO_WINDOW);
    command
}

/// Runs adb on the emulator and gives what it writes.
async fn adb(args: &[&str]) -> anyhow::Result<String> {
    let serial = format!("emulator-{PORT}");
    let output = command(sdk::adb_exe())
        .args(["-s", &serial])
        .args(args)
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(Duration::from_secs(10), output)
        .await
        .context("adb no responde")??;
    anyhow::ensure!(
        output.status.success(),
        "adb: {}",
        String::from_utf8_lossy(&output.stderr).trim()
    );
    Ok(String::from_utf8_lossy(&output.stdout).trim().to_string())
}

/// Whether the processor can run Android at full speed (the emulator checks it); if not, what is missing.
async fn check_acceleration() -> anyhow::Result<()> {
    let output = command(sdk::emulator_exe())
        .arg("-accel-check")
        .kill_on_drop(true)
        .output();
    let output = tokio::time::timeout(Duration::from_secs(20), output)
        .await
        .context("El emulador no responde")??;
    if output.status.success() {
        return Ok(());
    }
    let detail = String::from_utf8_lossy(&output.stdout);
    tracing::error!("[Android] Sin aceleración: {}", detail.trim());
    anyhow::bail!(
        "Windows no permite virtualizar: activa la virtualización en la BIOS y la «Plataforma del hipervisor de Windows» en las características de Windows."
    )
}

fn log_path() -> PathBuf {
    crate::server::paths::main()
        .join("logs")
        .join("emulator.log")
}

/// The last error the emulator wrote.
fn last_log_error() -> Option<String> {
    let bytes = std::fs::read(log_path()).ok()?;
    let text = String::from_utf8_lossy(&bytes);
    text.lines()
        .rev()
        .find(|line| ["FATAL", "PANIC", "ERROR"].iter().any(|l| line.contains(l)))
        .map(|line| line.trim().to_string())
}

/// Starts a profile. It answers once the emulator is open; Android takes a while more (Phase::Starting).
pub async fn start(id: &str) -> anyhow::Result<()> {
    let profile = profiles::get(id)?;
    anyhow::ensure!(
        sdk::has_image(&profile.image) && sdk::emulator_exe().is_file(),
        "Falta la versión de Android de este perfil: vuelve a instalarla."
    );
    let (stop, stopped) = watch::channel(false);
    {
        let mut state = state();
        anyhow::ensure!(
            state.running.is_none(),
            "Ya hay un Android abierto: ciérralo antes de abrir otro."
        );
        state.error = None;
        state.running = Some(Running {
            profile: profile.id.clone(),
            phase: Phase::Starting,
            stop,
        });
    }
    let child = match launch(&profile).await {
        Ok(child) => child,
        Err(e) => {
            state().running = None;
            return Err(e);
        }
    };
    tokio::spawn(async move {
        let error = watch_over(child, stopped).await.err();
        if let Some(e) = &error {
            tracing::error!("[Android] {}: {e:#}", profile.name);
        }
        let mut state = state();
        state.running = None;
        state.error = error.map(|e| (profile.id, format!("{e:#}")));
    });
    Ok(())
}

async fn launch(profile: &Profile) -> anyhow::Result<Child> {
    check_acceleration().await?;
    let path = log_path();
    if let Some(folder) = path.parent() {
        std::fs::create_dir_all(folder)?;
    }
    let log = std::fs::File::create(path)?;
    let mut child = command(sdk::emulator_exe())
        .args(["-avd", &profile.id])
        .args(["-port", &PORT.to_string()])
        .args(["-memory", &profile.ram_mb.to_string()])
        .args(["-gpu", "host"])
        .args(["-no-window", "-no-snapshot", "-no-boot-anim"])
        .stdout(log.try_clone()?)
        .stderr(log)
        .kill_on_drop(true)
        .spawn()
        .context("No se pudo abrir el emulador")?;
    // Without it, a crash of this app would leave the emulator open and unseen
    let tied = match child.raw_handle() {
        Some(handle) => system::close_with_app(handle),
        None => Err(anyhow::anyhow!("el emulador se ha cerrado al abrirse")),
    };
    if let Err(e) = tied {
        let _ = child.kill().await;
        return Err(e.context("No se pudo abrir el emulador"));
    }
    tracing::info!(
        "[Android] Abriendo «{}» ({} MB).",
        profile.name,
        profile.ram_mb
    );
    Ok(child)
}

/// Until it closes: Ok if it was asked to, or why it closed.
async fn watch_over(mut child: Child, mut stopped: watch::Receiver<bool>) -> anyhow::Result<()> {
    let boot = async {
        let started = Instant::now();
        while started.elapsed() < BOOT_TIMEOUT {
            if let Ok(value) = adb(&["shell", "getprop", "sys.boot_completed"]).await
                && value == "1"
            {
                tracing::info!("[Android] Listo en {} s.", started.elapsed().as_secs());
                set_phase(Phase::Running);
                // Nothing more to wait for: the emulator closing or being asked to
                return std::future::pending::<()>().await;
            }
            tokio::time::sleep(Duration::from_secs(2)).await;
        }
    };
    let result = tokio::select! {
        status = child.wait() => {
            let code = status.ok().and_then(|s| s.code()).unwrap_or(-1);
            let detail = last_log_error().unwrap_or_else(|| format!("código {code}"));
            Err(anyhow::anyhow!("El emulador se ha cerrado: {detail}"))
        }
        () = boot => Err(anyhow::anyhow!("Android no ha terminado de arrancar en 5 minutos.")),
        _ = stopped.wait_for(|stop| *stop) => Ok(()),
    };
    if child.id().is_some() {
        set_phase(Phase::Stopping);
        close(&mut child).await;
    }
    result
}

/// Asks the emulator to close, which saves the data of Android, and ends it if it doesn't.
async fn close(child: &mut Child) {
    let asked = adb(&["emu", "kill"]).await;
    if asked.is_ok()
        && tokio::time::timeout(STOP_TIMEOUT, child.wait())
            .await
            .is_ok()
    {
        tracing::info!("[Android] Emulador cerrado.");
        return;
    }
    tracing::warn!("[Android] El emulador no se cierra: se termina el proceso.");
    if let Some(pid) = child.id() {
        let _ = tokio::task::spawn_blocking(move || {
            crate::winsys::kill_tree(pid, "el emulador de Android")
        })
        .await;
    }
    let _ = child.wait().await;
}

pub fn stop(id: &str) -> anyhow::Result<()> {
    let mut state = state();
    let running = state
        .running
        .as_mut()
        .filter(|r| r.profile == id)
        .context("Ese Android no está abierto.")?;
    running.phase = Phase::Stopping;
    let _ = running.stop.send(true);
    Ok(())
}

/// With the app: closes the emulator and the server of adb.
pub async fn shutdown() {
    let running = state().running.as_ref().map(|r| r.profile.clone());
    let Some(id) = running else {
        return;
    };
    let _ = stop(&id);
    while state().running.is_some() {
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let _ = command(sdk::adb_exe()).arg("kill-server").status().await;
}
