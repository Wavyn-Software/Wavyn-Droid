//! The new versions of the apps of the library: the ones of the catalog signed by the same developer, wherever the one
//! there is came from.

use std::time::Duration;

use super::{downloads, store};
use crate::server::fdroid::{catalog, index};
use crate::server::settings;

/// After opening the app, to not get in the way of its start.
const FIRST: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(12 * 60 * 60);

/// The new version of an app, if there is one in the catalog.
pub fn available(app: &store::App) -> anyhow::Result<Option<catalog::Version>> {
    Ok(catalog::version(&app.package, Some(&app.certificate))?
        .filter(|version| version.version_code > app.version_code))
}

/// Looks for new versions and downloads the ones of the apps that update on their own.
pub async fn check(force: bool) -> anyhow::Result<()> {
    index::refresh(force).await?;
    for app in store::all()? {
        if app.auto_update && available(&app)?.is_some() {
            downloads::add(&app.package)?;
        }
    }
    Ok(())
}

/// Every 12 hours, if the user wants to and there is some app to update.
pub async fn watch() {
    tokio::time::sleep(FIRST).await;
    loop {
        let wanted = settings::get(settings::UPDATE_APPS).as_deref() == Some("true")
            && store::all().is_ok_and(|apps| apps.iter().any(|app| app.auto_update));
        if wanted && let Err(e) = check(false).await {
            tracing::warn!("[Library] No se pueden buscar actualizaciones: {e:#}");
        }
        tokio::time::sleep(EVERY).await;
    }
}
