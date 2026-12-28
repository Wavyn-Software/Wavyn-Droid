//! The library: the apps the user has, with their files (APK) and what is known of each one.
//!
//! - `import`: adding an app from a file, or a new version of one that is there.
//! - `store`: the database (the apps and their history).
//! - `downloads`: bringing apps from the catalog (`fdroid`).
//! - `updates`: looking for new versions of the ones there are.
//! - `routes`: the API (/api/library).
//!
//! The files are in %LOCALAPPDATA%\Wavyn-Droid\Apps\<package>\<version>, exactly as they came.

pub mod downloads;
pub mod import;
pub mod routes;
pub mod store;
pub mod updates;

use std::path::PathBuf;

use super::android;

pub fn directory() -> PathBuf {
    android::directory().join("Apps")
}

/// Where the files are while they are received and read.
pub fn incoming() -> PathBuf {
    directory().join(".incoming")
}

/// Removes what an import left half done if the app was closed.
pub fn initialize() {
    let _ = std::fs::remove_dir_all(incoming());
}
