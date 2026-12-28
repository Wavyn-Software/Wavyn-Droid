//! The library: the apps the user has, with their files (APK) and what is known of each one.
//!
//! - `import`: adding an app from a file, or a new version of one that is there.
//! - `store`: the database (the apps and their history).
//! - `apkmirror`: the store the window opens, whose downloads come here.
//! - `updates`: looking for new versions in it.
//! - `routes`: the API (/api/library).
//!
//! The files are in %LOCALAPPDATA%\Wavyn-Droid\Apps\<package>\<version>, exactly as they came.

pub mod apkmirror;
pub mod import;
pub mod routes;
pub mod store;
pub mod updates;

use std::path::PathBuf;

use super::paths;

pub fn directory() -> PathBuf {
    paths::local().join("Apps")
}

/// Where the files are while they are received and read.
pub fn incoming() -> PathBuf {
    directory().join(".incoming")
}

/// Removes what an import left half done if the app was closed.
pub fn initialize() {
    let _ = std::fs::remove_dir_all(incoming());
    tokio::task::spawn_blocking(|| {
        if let Err(e) = import::find_icons() {
            tracing::warn!("[Library] {e:#}");
        }
    });
}
