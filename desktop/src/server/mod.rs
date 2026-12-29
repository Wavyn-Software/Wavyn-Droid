//! The server of the app, in this process: the database (the settings), the API (/api, in the router of web.rs) and the
//! updates.

use crate::i18n::tr;

pub mod adblock;
pub mod android;
pub mod api;
pub mod apk;
pub mod db;
pub mod diagnostics;
pub mod files;
pub mod library;
pub mod settings;
pub mod update;

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{LazyLock, OnceLock};
use std::time::Duration;

/// The API of Wavyn (server-backend): the updates. `WAVYN_BACKEND_URL` changes it in development (the local backend,
/// http://localhost:5200).
pub static BACKEND: LazyLock<String> = LazyLock::new(|| {
    std::env::var("WAVYN_BACKEND_URL")
        .ok()
        .filter(|url| !url.is_empty())
        .map(|url| url.trim_end_matches('/').to_string())
        .unwrap_or_else(|| "https://bcknd.xtomanuel.dev".into())
});

/// The folders of the data (%APPDATA%\Wavyn-Droid).
pub mod paths {
    use std::path::PathBuf;

    pub fn main() -> PathBuf {
        let appdata = std::env::var_os("APPDATA").unwrap_or_else(|| ".".into());
        PathBuf::from(appdata).join("Wavyn-Droid")
    }

    /// %LOCALAPPDATA%\Wavyn-Droid: what takes a lot of space and never leaves this computer (the apps).
    pub fn local() -> PathBuf {
        let local = std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into());
        PathBuf::from(local).join("Wavyn-Droid")
    }

    pub fn database() -> PathBuf {
        main().join("Database")
    }

    pub fn create() {
        let _ = std::fs::create_dir_all(database());
    }
}

/// The HTTP client of the server (the backend).
pub fn http() -> &'static reqwest::Client {
    static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
        reqwest::Client::builder()
            .user_agent(concat!("Wavyn-Droid/", env!("WAVYN_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .build()
            .expect("http client")
    });
    &CLIENT
}

/// What the server asks of the desktop app: applying the settings and running the downloaded installer.
pub trait Host: Send + Sync {
    /// The texts outside the page (the menu of the tray) are in another language.
    fn language_changed(&self);
    fn apply_auto_start(&self, enabled: bool);
    /// The new version, if there is one: the page says so.
    fn available_version(&self) -> Option<String>;
    fn install_update(&self, installer: &Path, version: Option<&str>) -> anyhow::Result<()>;
}

static HOST: OnceLock<Box<dyn Host>> = OnceLock::new();

pub fn host() -> Option<&'static dyn Host> {
    HOST.get().map(|host| host.as_ref())
}

// ── The application ──────────────────────────────────────────────────────────────────────────────────────────────────

static STARTED: AtomicBool = AtomicBool::new(false);

/// The database and the defaults, before anything else.
pub fn bootstrap(host: Box<dyn Host>) -> anyhow::Result<()> {
    let _ = HOST.set(host);
    paths::create();
    db::init()?;
    settings::initialize_defaults()?;
    settings::set_logged(settings::LANGUAGE, crate::i18n::language());
    Ok(())
}

/// Starts what runs in the background.
pub async fn initialize() -> anyhow::Result<()> {
    if STARTED.swap(true, Ordering::SeqCst) {
        return Ok(());
    }
    library::initialize();
    start_updates();
    tracing::info!("Aplicación iniciada.");
    Ok(())
}

/// Only once: restarting from the tray doesn't start another.
fn start_updates() {
    static WATCH: std::sync::Once = std::sync::Once::new();
    WATCH.call_once(|| {
        tokio::spawn(library::updates::watch());
    });
}

pub async fn shutdown() {
    if !STARTED.swap(false, Ordering::SeqCst) {
        return;
    }
    android::stop().await;
    db::close();
    tracing::info!("Aplicación detenida.");
}

/// Closes and starts again what runs in the background (the menu of the tray).
pub async fn restart() -> anyhow::Result<()> {
    tracing::info!("Reiniciando aplicación...");
    STARTED.store(false, Ordering::SeqCst);
    initialize().await
}

/// Installs the downloaded update (`version`, the one the page shows): the desktop app closes everything and its
/// updater runs the installer.
pub fn install_update(version: Option<&str>) -> anyhow::Result<PathBuf> {
    let installer = update::installer_path()
        .ok_or_else(|| anyhow::anyhow!(tr!("desktop.mod.thereIsNoInstallerReady")))?;
    update::mark_installing()?;
    if let Some(host) = host()
        && let Err(e) = host.install_update(&installer, version)
    {
        update::installing_failed();
        return Err(e);
    }
    Ok(installer)
}
