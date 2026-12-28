//! The Android the apps run on: the official emulator and its virtual devices, with everything they need downloaded from
//! the repository of the Android SDK. Neither Java nor Android Studio are needed.
//!
//! - `catalog`: what the repository of Google offers (the tools, the system images, the licenses).
//! - `sdk`: where the SDK is and what is installed; downloading and installing its packages.
//! - `profiles`: the virtual devices (the database and the files of each AVD).
//! - `emulator`: starting, watching and stopping them, and adb.
//! - `routes`: the API of all of it (/api/android).

pub mod catalog;
pub mod emulator;
pub mod profiles;
pub mod routes;
pub mod sdk;
mod system;

pub use system::free_disk;

use std::path::PathBuf;

/// %LOCALAPPDATA%\Wavyn-Droid: the SDK and the virtual devices, which take gigabytes and never leave this computer.
pub fn directory() -> PathBuf {
    let local = std::env::var_os("LOCALAPPDATA").unwrap_or_else(|| ".".into());
    PathBuf::from(local).join("Wavyn-Droid")
}
