//! The Android the apps run in. It is never seen as such: it starts hidden with the first app that is opened, and the pages
//! show only its screen.
//!
//! - `download`: the emulator and Android itself, the first time.
//! - `prepare`: leaving Android ready to take orders, also the first time.
//! - `machine`: the virtual machine (QEMU).
//! - `adb`: the orders to Android.
//! - `screen`: the size and the position of the device, for each app.
//! - `upgrade`: a new Android in place of the one in use, keeping the apps and their data.
//! - `region`: the language of the app and the time zone of Windows.
//! - `virtualization`: whether Windows allows it.
//! - `routes`: its API (/api/android), with the screen for the pages.

mod adb;
mod download;
mod machine;
mod prepare;
mod progress;
mod region;
pub mod routes;
pub mod screen;
mod upgrade;
mod virtualization;

use crate::i18n::tr;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use anyhow::Context;
use rusqlite::params;
use serde::Serialize;

use self::adb::Adb;
use self::machine::{Closed, Graphics, Job, Machine};
use self::progress::{Progress, Stage};
use self::screen::Screen;
use crate::server::db;
use crate::server::library::store::{self, App};
use crate::server::settings;

/// What is installed in Android, with the version of the library it came from. The ones that are no longer in the library
/// stay here until they are uninstalled.
pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS android_apps (
        package TEXT PRIMARY KEY,
        sha256 TEXT NOT NULL
    );";

const BOOT_LIMIT: Duration = Duration::from_secs(180);
/// The first time, Android prepares its own things: three times slower.
const FIRST_BOOT_LIMIT: Duration = Duration::from_secs(600);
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
    /// The bytes downloaded and the total, while it downloads.
    download: Option<(u64, u64)>,
    /// Changing Android for a newer one.
    upgrading: bool,
    /// While it opens an app.
    progress: Option<Progress>,
    /// The app that is open, or the one that was wanted.
    package: Option<String>,
    error: Option<String>,
    running: Option<Arc<Running>>,
}

static STATE: Mutex<State> = Mutex::new(State {
    phase: Phase::Off,
    step: "",
    download: None,
    upgrading: false,
    progress: None,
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
    download: Option<(u64, u64)>,
    upgrading: bool,
    /// What is done of opening the app, from 0 to 1, and the seconds left.
    progress: Option<(f64, u64)>,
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
    let (phase, step, download, upgrading, progress, package, error, password, graphics) = {
        let state = state();
        let running = state.running.as_ref();
        (
            state.phase,
            state.step,
            state.download,
            state.upgrading,
            state.progress.as_ref().map(|p| p.get(state.download)),
            state.package.clone(),
            state.error.clone(),
            running.map(|running| running.machine.password.clone()),
            running.map(|running| running.machine.graphics),
        )
    };
    let side = graphics.unwrap_or_else(best_graphics).side();
    let app = package.as_deref().map(store::find).transpose()?.flatten();
    let screen = package.as_deref().map(screen::of).transpose()?;
    let screen = screen.unwrap_or_default();
    Ok(Status {
        installed: prepare::installed(),
        phase,
        step,
        download,
        upgrading,
        progress: progress.filter(|_| phase == Phase::Starting),
        name: app.map(|app| app.name),
        package,
        error,
        screen,
        size: screen.size(side),
        side,
        password: password.filter(|_| phase == Phase::Ready),
    })
}

/// For the report (diagnostics.rs).
pub fn diagnostics() -> Vec<String> {
    let state = state();
    let mut lines = vec![
        format!("Virtualización: {:?}", virtualization::check()),
        format!("Android descargado: {}", prepare::installed()),
        format!("Dibuja con: {:?}", best_graphics()),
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
        state.progress = None;
        state.error = None;
    }
    tracing::info!("[Android] Se abre {}.", app.package);
    tokio::spawn(async move {
        let _one = WORK.lock().await;
        let result = open(&app).await;
        let mut state = state();
        state.upgrading = false;
        // Turned off meanwhile
        if state.phase != Phase::Starting {
            return;
        }
        match result {
            Ok(()) => {
                state.phase = Phase::Ready;
                if let Some((stage, took)) = state.progress.take().and_then(|p| p.end()) {
                    progress::remember(stage, took);
                }
            }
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
    let mut state = state();
    state.step = text;
    state.download = None;
}

/// The same, with its part of the progress.
fn stage(stage: Stage, text: &'static str) {
    step(text);
    let ended = state().progress.as_mut().and_then(|p| p.enter(stage));
    if let Some((stage, took)) = ended {
        progress::remember(stage, took);
    }
}

fn plan(stages: &[Stage]) {
    let new = Progress::new(stages);
    state().progress = Some(new);
}

/// Leaves the work halfway if Android is turned off meanwhile.
async fn unless_off<T>(work: impl Future<Output = anyhow::Result<T>>) -> anyhow::Result<T> {
    let off = async {
        while state().phase == Phase::Starting {
            tokio::time::sleep(Duration::from_millis(300)).await;
        }
    };
    tokio::select! {
        result = work => result,
        () = off => anyhow::bail!(tr!("droid.desktop.android.turnedOff")),
    }
}

/// The first time: downloading everything and preparing it.
async fn get_ready() -> anyhow::Result<()> {
    stage(Stage::Download, tr!("droid.desktop.step.downloading"));
    unless_off(prepare::download(false, downloading)).await?;
    stage(Stage::Prepare, tr!("droid.desktop.step.preparing"));
    unless_off(prepare::unpack()).await
}

fn downloading(done: u64, total: u64) {
    state().download = Some((done, total));
}

/// Puts the new Android in place of the one in use. Without a connection or room in the disk, the old one is good enough.
async fn get_new() -> anyhow::Result<()> {
    state().upgrading = true;
    stage(Stage::Download, tr!("droid.desktop.step.downloadingNew"));
    unless_off(prepare::download(true, downloading)).await?;
    stage(Stage::Upgrade, tr!("droid.desktop.step.upgrading"));
    let new = async {
        unless_off(prepare::android()).await?;
        upgrade::apply().await
    };
    let result = new.await;
    if result.is_err() {
        upgrade::undo().await?;
        if state().phase == Phase::Starting {
            upgrade::reject();
        }
    }
    if result.is_ok() || state().phase == Phase::Starting {
        prepare::clean().await;
    }
    result
}

/// The graphics card, unless it was already seen that this computer can't with this emulator.
fn best_graphics() -> Graphics {
    if settings::get(settings::WITHOUT_CARD).as_deref() == Some(download::EMULATOR.sha256) {
        Graphics::Processor
    } else {
        Graphics::Card
    }
}

async fn open(app: &App) -> anyhow::Result<()> {
    let previous = state().package.replace(app.package.clone());
    let missing = if installed_version(&app.package)?.as_ref() == Some(&app.sha256) {
        [].as_slice()
    } else {
        &[Stage::Install]
    };
    let running = start(&[missing, &[Stage::Open]].concat()).await?;
    let adb = &running.adb;

    uninstall_removed(adb).await?;
    if installed_version(&app.package)?.as_ref() != Some(&app.sha256) {
        stage(Stage::Install, tr!("droid.desktop.step.installing"));
        install(adb, app).await?;
    }

    stage(Stage::Open, tr!("droid.desktop.step.opening"));
    if let Some(previous) = previous.filter(|p| *p != app.package && is_plain(p)) {
        let _ = adb.shell(&format!("am force-stop {previous}")).await;
    }
    let screen = screen::of(&app.package)?.commands(running.machine.graphics.side());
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

/// Android, started if it was off. `then`: what comes after, for the progress.
async fn start(then: &[Stage]) -> anyhow::Result<Arc<Running>> {
    let current = state().running.clone();
    if let Some(running) = current {
        if running.machine.is_running().await {
            plan(then);
            return Ok(running);
        }
        state().running = None;
    }

    upgrade::recover().await?;
    let before: &[Stage] = if !prepare::installed() {
        &[Stage::Download, Stage::Prepare, Stage::FirstStart]
    } else if upgrade::outdated() {
        &[Stage::Download, Stage::Upgrade, Stage::FirstStart]
    } else if upgrade::pending() || !machine::has_device() {
        &[Stage::FirstStart]
    } else {
        &[Stage::Start]
    };
    plan(&[before, then].concat());
    if !prepare::installed() {
        get_ready().await?;
    }
    if upgrade::outdated()
        && let Err(e) = get_new().await
    {
        // Turned off meanwhile
        if state().phase != Phase::Starting {
            return Err(e);
        }
        tracing::warn!("[Android] No se puede poner el nuevo: {e:#}");
        plan(&[&[Stage::Start], then].concat());
        state().upgrading = false;
    }
    if upgrade::pending() {
        return start_new().await;
    }
    step(tr!("droid.desktop.step.preparing"));
    let mut limit = BOOT_LIMIT;
    if machine::prepare().await? {
        db::with(|db| db.execute("DELETE FROM android_apps", []))?;
        limit = FIRST_BOOT_LIMIT;
    }
    boot_best(limit).await
}

/// The first time of a new Android in place of another. If it doesn't work, back to the old one.
async fn start_new() -> anyhow::Result<Arc<Running>> {
    state().upgrading = true;
    let result = async {
        let running = boot_best(FIRST_BOOT_LIMIT).await?;
        if let Err(e) = upgrade::check(&running.adb).await {
            running.machine.finish(Duration::ZERO).await;
            state().running = None;
            return Err(e);
        }
        Ok(running)
    };
    match result.await {
        Ok(running) => {
            if let Err(e) = upgrade::finish().await {
                tracing::warn!("[Android] Queda el anterior: {e:#}");
            }
            tracing::info!("[Android] Actualizado.");
            Ok(running)
        }
        // Turned off meanwhile: it goes on the next time
        Err(e) if state().phase != Phase::Starting => Err(e),
        Err(e) => {
            tracing::error!("[Android] El nuevo no funciona, vuelve el anterior: {e:#}");
            step(tr!("droid.desktop.step.preparing"));
            upgrade::undo().await?;
            upgrade::reject();
            state().upgrading = false;
            boot_best(BOOT_LIMIT).await
        }
    }
}

/// With the graphics card, or else with the processor.
async fn boot_best(limit: Duration) -> anyhow::Result<Arc<Running>> {
    if best_graphics() == Graphics::Processor {
        return boot(Graphics::Processor, limit).await;
    }
    match boot(Graphics::Card, limit).await {
        Err(e) if state().phase == Phase::Starting => {
            tracing::warn!("[Android] No funciona con la tarjeta gráfica: {e:#}");
            let running = boot(Graphics::Processor, limit).await?;
            // If it closed, the reason was the card: the next time, without trying. If not, this computer may be busy
            if e.is::<Closed>() {
                settings::set_logged(settings::WITHOUT_CARD, download::EMULATOR.sha256);
            }
            Ok(running)
        }
        result => result,
    }
}

async fn boot(graphics: Graphics, limit: Duration) -> anyhow::Result<Arc<Running>> {
    let started = std::time::Instant::now();
    let job = Job::new()?;
    let machine = Machine::start(&job, "device", graphics).await?;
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
    }
    let kind = if limit == FIRST_BOOT_LIMIT {
        Stage::FirstStart
    } else {
        Stage::Start
    };
    stage(kind, tr!("droid.desktop.step.starting"));

    let ready = async {
        let booted = "getprop sys.boot_completed";
        running
            .adb
            .wait(&running.machine, limit, booted, "1")
            .await?;
        set_up(&running.adb).await
    };
    if let Err(e) = ready.await {
        running.machine.finish(Duration::ZERO).await;
        state().running = None;
        return Err(e);
    }
    tracing::info!(
        "[Android] Listo en {} s ({graphics:?}).",
        started.elapsed().as_secs()
    );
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

/// What this computer decides: its keyboard, its time zone and the language of the app.
async fn set_up(adb: &Adb) -> anyhow::Result<()> {
    // Without its welcome assistant, only seen the first time
    adb.shell(
        "[ \"$(settings get global device_provisioned)\" = 1 ] || { \
         pm disable-user --user 0 org.lineageos.setupwizard; \
         settings put secure user_setup_complete 1; \
         settings put global device_provisioned 1; }",
    )
    .await?;
    // The keyboard on the screen only gets in the way, and loses keys while it opens. The animations between screens only
    // make it slower. And nothing over the app: neither the circle where it is touched, nor the bars of Android, nor its
    // notifications
    adb.shell(
        "settings put secure show_ime_with_hard_keyboard 0; \
         settings put global window_animation_scale 0; \
         settings put global transition_animation_scale 0; \
         settings put system show_touches 0; \
         settings put global override_desktop_mode_features 0; \
         content insert --uri content://lineagesettings/system \
         --bind name:s:navigation_bar_hint --bind value:s:0; \
         cmd overlay enable-exclusive --category com.android.internal.systemui.navbar.gestural; \
         cmd statusbar send-disable-flag clock system-icons notification-icons notification-peek \
         statusbar-expansion",
    )
    .await?;
    if let Some(zone) = region::time_zone() {
        adb.shell(&format!("cmd alarm set-timezone {zone}")).await?;
    }
    set_language(adb).await
}

/// Changing it takes a while: only if it is another one.
async fn set_language(adb: &Adb) -> anyhow::Result<()> {
    let locale = region::locale();
    if adb.shell("cmd locale get-device-locale").await? != locale {
        adb.shell(&format!("cmd locale set-device-locale {locale}"))
            .await?;
    }
    Ok(())
}

/// The app is in another language: Android too, now if it is on or else when it starts.
pub fn language_changed() {
    tokio::spawn(async {
        let _one = WORK.lock().await;
        let running = state().running.clone();
        if let Some(running) = running
            && let Err(e) = set_language(&running.adb).await
        {
            tracing::warn!("[Android] No se pudo cambiar el idioma: {e:#}");
        }
    });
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
        let copy = async {
            adb.shell(&format!("mkdir -p {to}")).await?;
            adb.push(&file, &to).await
        };
        copy.await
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
        let side = running.machine.graphics.side();
        running.adb.shell(&screen.commands(side)).await?;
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
