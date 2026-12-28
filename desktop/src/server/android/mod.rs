//! The Android the apps run in. It is never seen as such: it starts hidden with the first app that is opened, and the pages
//! show only its screen.
//!
//! - `machine`: the virtual machine (QEMU).
//! - `adb`: the orders to Android.
//! - `screen`: the size and the position of the device, for each app.
//! - `region`: the language and the time zone, the ones of Windows.
//! - `virtualization`: whether Windows allows it.
//! - `routes`: its API (/api/android), with the screen for the pages.

mod adb;
mod machine;
mod region;
pub mod routes;
pub mod screen;
mod virtualization;

use crate::i18n::tr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anyhow::Context;
use rusqlite::params;
use serde::Serialize;

use self::adb::Adb;
use self::machine::{Job, Machine};
use self::screen::Screen;
use crate::server::db;
use crate::server::library::store::{self, App};

/// What is installed in Android, with the version of the library it came from. The ones that are no longer in the library
/// stay here until they are uninstalled.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS android_apps (
        package TEXT PRIMARY KEY,
        sha256 TEXT NOT NULL
    );";

const BOOT_LIMIT: Duration = Duration::from_secs(180);
const POWER_OFF_LIMIT: Duration = Duration::from_secs(25);

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Phase {
    #[default]
    Off,
    /// Starting Android or opening an app.
    Starting,
    Ready,
    Stopping,
    Failed,
}

struct Running {
    machine: Machine,
    adb: Adb,
    _job: Job,
}

struct State {
    phase: Phase,
    /// What it is doing, for the user.
    step: &'static str,
    /// The app that is open, or the one that was wanted.
    package: Option<String>,
    error: Option<String>,
    running: Option<Arc<Running>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    phase: Phase::Off,
    step: "",
    package: None,
    error: None,
    running: None,
});

/// Opening, uninstalling and turning off, one at a time.
static WORK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

fn state() -> MutexGuard<'static, State> {
    STATE.lock().unwrap_or_else(|e| e.into_inner())
}

#[derive(Serialize)]
pub struct Status {
    /// Whether the files of Android are in this computer.
    installed: bool,
    phase: Phase,
    step: &'static str,
    package: Option<String>,
    name: Option<String>,
    error: Option<String>,
    screen: Screen,
    size: (u32, u32),
    /// The side of the square the screen is in the middle of.
    side: u32,
    /// Of the connection to the screen.
    password: Option<String>,
}

pub fn status() -> anyhow::Result<Status> {
    let (phase, step, package, error, password) = {
        let state = state();
        let running = state.running.as_ref();
        (
            state.phase,
            state.step,
            state.package.clone(),
            state.error.clone(),
            running.map(|running| running.machine.password.clone()),
        )
    };
    let app = package.as_deref().map(store::find).transpose()?.flatten();
    let screen = package.as_deref().map(screen::of).transpose()?;
    let screen = screen.unwrap_or_default();
    Ok(Status {
        installed: machine::installed(),
        phase,
        step,
        name: app.map(|app| app.name),
        package,
        error,
        screen,
        size: screen.size(),
        side: screen::SIDE,
        password: password.filter(|_| phase == Phase::Ready),
    })
}

/// For the report (diagnostics.rs).
pub fn diagnostics() -> Vec<String> {
    let state = state();
    let mut lines = vec![
        format!("Virtualización: {:?}", virtualization::check()),
        format!("Android descargado: {}", machine::installed()),
        format!("Android: {:?} {}", state.phase, state.step),
    ];
    lines.extend(
        state
            .package
            .iter()
            .map(|package| format!("Aplicación: {package}")),
    );
    lines.extend(state.error.iter().map(|error| format!("Error: {error}")));
    lines
}

fn screen_port() -> Option<u16> {
    let state = state();
    state.running.as_ref().map(|r| r.machine.screen_port)
}

/// Opens an app of the library, starting Android if it is off. It returns at once: `status` says how it goes.
pub fn launch(package: &str) -> anyhow::Result<()> {
    anyhow::ensure!(machine::installed(), tr!("droid.desktop.android.missing"));
    virtualization::ensure()?;
    let app = store::get(package)?;
    anyhow::ensure!(
        is_plain(&app.package),
        tr!("droid.desktop.android.invalidName")
    );
    {
        let mut state = state();
        anyhow::ensure!(
            !matches!(state.phase, Phase::Starting | Phase::Stopping),
            tr!("droid.desktop.android.busy")
        );
        state.phase = Phase::Starting;
        state.step = tr!("droid.desktop.step.opening");
        state.error = None;
    }
    tracing::info!("[Android] Se abre {}.", app.package);
    tokio::spawn(async move {
        let _one = WORK.lock().await;
        let result = open(&app).await;
        let mut state = state();
        // Turned off meanwhile
        if state.phase != Phase::Starting {
            return;
        }
        match result {
            Ok(()) => state.phase = Phase::Ready,
            Err(e) => {
                tracing::error!("[Android] {}: {e:#}", app.package);
                state.phase = Phase::Failed;
                state.error = Some(format!("{e:#}"));
            }
        }
    });
    Ok(())
}

fn step(text: &'static str) {
    state().step = text;
}

async fn open(app: &App) -> anyhow::Result<()> {
    let previous = state().package.replace(app.package.clone());
    let running = start().await?;
    let adb = &running.adb;

    uninstall_removed(adb).await?;
    if installed_version(&app.package)?.as_ref() != Some(&app.sha256) {
        step(tr!("droid.desktop.step.installing"));
        install(adb, app).await?;
    }

    step(tr!("droid.desktop.step.opening"));
    if let Some(previous) = previous.filter(|p| *p != app.package && is_plain(p)) {
        let _ = adb.shell(&format!("am force-stop {previous}")).await;
    }
    let screen = screen::of(&app.package)?.commands();
    adb.shell(&format!(
        "input keyevent KEYCODE_WAKEUP; wm dismiss-keyguard; {screen}"
    ))
    .await?;
    let found = adb
        .shell(&format!(
            "cmd package resolve-activity --brief -a android.intent.action.MAIN \
             -c android.intent.category.LAUNCHER {}",
            app.package
        ))
        .await?;
    let activity = found
        .lines()
        .last()
        .map(str::trim)
        .filter(|line| line.starts_with(&format!("{}/", app.package)) && is_plain(line))
        .context(tr!("droid.desktop.android.nothingToOpen"))?;
    let answer = adb.shell(&format!("am start -n '{activity}'")).await?;
    anyhow::ensure!(
        !answer.contains("Error"),
        "{}",
        tr!("droid.desktop.android.cantOpen", error = answer)
    );
    Ok(())
}

/// Android, started if it was off.
async fn start() -> anyhow::Result<Arc<Running>> {
    let current = state().running.clone();
    if let Some(running) = current {
        if running.machine.is_running().await {
            return Ok(running);
        }
        state().running = None;
    }

    step(tr!("droid.desktop.step.preparing"));
    if machine::prepare().await? {
        db::with(|db| db.execute("DELETE FROM android_apps", []))?;
    }
    let started = std::time::Instant::now();
    let job = Job::new()?;
    let machine = Machine::start(&job).await?;
    let adb = Adb::start(&job, machine.adb_port)?;
    let running = Arc::new(Running {
        machine,
        adb,
        _job: job,
    });
    {
        let mut state = state();
        // Turned off meanwhile
        anyhow::ensure!(
            state.phase == Phase::Starting,
            tr!("droid.desktop.android.turnedOff")
        );
        state.running = Some(running.clone());
        state.step = tr!("droid.desktop.step.starting");
    }

    let ready = async {
        running.machine.skip_menu().await;
        running.adb.wait(&running.machine, BOOT_LIMIT).await?;
        set_up(&running.adb).await
    };
    if let Err(e) = ready.await {
        running.machine.finish(Duration::ZERO).await;
        state().running = None;
        return Err(e);
    }
    tracing::info!("[Android] Listo en {} s.", started.elapsed().as_secs());
    tokio::spawn(watch(running.clone()));
    Ok(running)
}

/// Says so if Android closes by itself.
async fn watch(running: Arc<Running>) {
    loop {
        tokio::time::sleep(Duration::from_secs(2)).await;
        let result = running.machine.check().await;
        let mut state = state();
        let same = state
            .running
            .as_ref()
            .is_some_and(|r| Arc::ptr_eq(r, &running));
        if !same || state.phase == Phase::Stopping {
            return;
        }
        if let Err(e) = result {
            state.running = None;
            if state.phase == Phase::Ready {
                state.phase = Phase::Failed;
                state.error = Some(e.to_string());
            }
            return;
        }
    }
}

/// What this computer decides: its keyboard, its time zone and its language.
async fn set_up(adb: &Adb) -> anyhow::Result<()> {
    // The one on the screen only gets in the way, and loses keys while it opens
    adb.shell("settings put secure show_ime_with_hard_keyboard 0")
        .await?;
    // Without the animations between screens: they only make it slower
    adb.shell(
        "settings put global window_animation_scale 0; settings put global transition_animation_scale 0",
    )
    .await?;
    if let Some(zone) = region::time_zone() {
        adb.shell(&format!("cmd alarm set-timezone {zone}")).await?;
    }
    // Changing the language takes a while: only if it is another one
    if let Some(locale) = region::locale()
        && adb.shell("cmd locale get-device-locale").await? != locale
    {
        adb.shell(&format!("cmd locale set-device-locale {locale}"))
            .await?;
    }
    Ok(())
}

// ── The apps in Android ──────────────────────────────────────────────────────────────────────────────────────────────

/// The names that go in a command of Android.
fn is_plain(name: &str) -> bool {
    !name.is_empty()
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._/$".contains(c))
}

fn installed_version(package: &str) -> rusqlite::Result<Option<String>> {
    use rusqlite::OptionalExtension;
    db::with(|db| {
        db.query_row(
            "SELECT sha256 FROM android_apps WHERE package = ?1",
            [package],
            |row| row.get(0),
        )
        .optional()
    })
}

async fn install(adb: &Adb, app: &App) -> anyhow::Result<()> {
    let folder = app.path();
    let (data, apks): (Vec<_>, Vec<_>) = app
        .files
        .iter()
        .map(|name| folder.join(name))
        .partition(|file| file.extension().is_some_and(|e| e == "obb"));
    adb.install(&apks)
        .await
        .context(tr!("droid.desktop.android.cantInstall"))?;
    for file in data {
        let to = format!("/sdcard/Android/obb/{}/", app.package);
        adb.push(&file, &to)
            .await
            .context(tr!("droid.desktop.android.cantCopyData"))?;
    }
    db::with(|db| {
        db.execute(
            "INSERT INTO android_apps (package, sha256) VALUES (?1, ?2)
             ON CONFLICT(package) DO UPDATE SET sha256 = excluded.sha256",
            params![app.package, app.sha256],
        )
    })?;
    Ok(())
}

/// The ones that were removed from the library with Android off.
async fn uninstall_removed(adb: &Adb) -> anyhow::Result<()> {
    let removed: Vec<String> = db::with(|db| {
        db.prepare(
            "SELECT package FROM android_apps WHERE package NOT IN (SELECT package FROM apps)",
        )?
        .query_map([], |row| row.get(0))?
        .collect()
    })?;
    for package in removed {
        match adb.uninstall(&package).await {
            Ok(()) => tracing::info!("[Android] {package} desinstalada."),
            // It isn't there anymore
            Err(e) if e.to_string().contains("DELETE_FAILED_INTERNAL_ERROR") => {}
            Err(e) => {
                tracing::warn!("[Android] No se puede desinstalar {package}: {e:#}");
                continue;
            }
        }
        db::with(|db| db.execute("DELETE FROM android_apps WHERE package = ?1", [&package]))?;
    }
    Ok(())
}

/// An app is no longer in the library: out of Android too, now if it is on or else the next time.
pub async fn removed(package: &str) {
    let is_open = state().package.as_deref() == Some(package);
    if is_open {
        // Nothing else is open: it isn't worth the memory
        uninstall_now().await;
        stop().await;
        state().package = None;
    } else {
        uninstall_now().await;
    }
}

async fn uninstall_now() {
    let _one = WORK.lock().await;
    let running = state().running.clone();
    if let Some(running) = running
        && let Err(e) = uninstall_removed(&running.adb).await
    {
        tracing::warn!("[Android] {e:#}");
    }
}

// ── With Android on ──────────────────────────────────────────────────────────────────────────────────────────────────

fn ready() -> anyhow::Result<Arc<Running>> {
    let state = state();
    state
        .running
        .clone()
        .filter(|_| state.phase == Phase::Ready)
        .context(tr!("droid.desktop.android.off"))
}

/// Changes the screen of an app, at once if it is the one that is open.
pub async fn set_screen(package: &str, screen: Screen) -> anyhow::Result<()> {
    store::get(package)?;
    screen::save(package, screen)?;
    if state().package.as_deref() == Some(package)
        && let Ok(running) = ready()
    {
        running.adb.shell(&screen.commands()).await?;
    }
    Ok(())
}

/// The «back» of Android.
pub async fn back() -> anyhow::Result<()> {
    ready()?.adb.shell("input keyevent KEYCODE_BACK").await?;
    Ok(())
}

/// Turns Android off, so that it saves everything.
pub async fn stop() {
    let (running, was) = {
        let mut state = state();
        let Some(running) = state.running.clone() else {
            // Not even started: `start` sees it
            state.phase = Phase::Off;
            return;
        };
        let was = std::mem::replace(&mut state.phase, Phase::Stopping);
        state.step = tr!("droid.desktop.step.stopping");
        (running, was)
    };
    let ordered = was != Phase::Starting && running.adb.shell("reboot -p").await.is_ok();
    let limit = if ordered {
        POWER_OFF_LIMIT
    } else {
        Duration::ZERO
    };
    running.machine.finish(limit).await;
    tracing::info!("[Android] Apagado.");
    let mut state = state();
    state.running = None;
    state.phase = Phase::Off;
    state.error = None;
}
