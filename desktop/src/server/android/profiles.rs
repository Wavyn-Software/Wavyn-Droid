//! The Android profiles: each one is a virtual device (AVD) with its version of Android and its limits. The database has
//! the list; the files of the AVD are written here, as avdmanager would, and keep the apps and their data.

use std::path::{Path, PathBuf};

use rusqlite::{OptionalExtension, Row, params};
use serde::{Deserialize, Serialize};

use super::catalog::{self, ImageKind};
use super::sdk;
use crate::server::db;

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS android_profiles (
        id TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        image TEXT NOT NULL,
        width INTEGER NOT NULL,
        height INTEGER NOT NULL,
        density INTEGER NOT NULL,
        ram_mb INTEGER NOT NULL,
        cores INTEGER NOT NULL,
        created_at INTEGER NOT NULL
    );";

const COLUMNS: &str = "id, name, image, width, height, density, ram_mb, cores";

/// What is asked for in a new profile.
#[derive(Clone, Debug, Deserialize)]
pub struct Options {
    pub name: String,
    /// The path of the system image: system-images;android-34;default;x86_64.
    pub image: String,
    pub width: u32,
    pub height: u32,
    pub density: u32,
    pub ram_mb: u32,
    pub cores: u32,
}

#[derive(Clone, Debug, Serialize)]
pub struct Profile {
    /// Also the name of its AVD.
    pub id: String,
    pub name: String,
    pub image: String,
    pub width: u32,
    pub height: u32,
    pub density: u32,
    pub ram_mb: u32,
    pub cores: u32,
}

impl Options {
    fn check(&mut self) -> anyhow::Result<()> {
        self.name = self.name.trim().to_string();
        let length = self.name.chars().count();
        anyhow::ensure!(
            (1..=40).contains(&length) && !self.name.chars().any(char::is_control),
            "El nombre debe tener entre 1 y 40 caracteres."
        );
        anyhow::ensure!(
            catalog::parse_image(&self.image).is_some(),
            "Esa versión de Android no es válida."
        );
        anyhow::ensure!(
            (320..=3840).contains(&self.width) && (320..=3840).contains(&self.height),
            "La resolución debe estar entre 320 y 3840 píxeles por lado."
        );
        anyhow::ensure!(
            (120..=640).contains(&self.density),
            "La densidad debe estar entre 120 y 640."
        );
        anyhow::ensure!(
            (1536..=8192).contains(&self.ram_mb),
            "La memoria debe estar entre 1536 y 8192 MB."
        );
        anyhow::ensure!(
            (1..=8).contains(&self.cores),
            "Los núcleos deben estar entre 1 y 8."
        );
        Ok(())
    }
}

fn read(row: &Row) -> rusqlite::Result<Profile> {
    Ok(Profile {
        id: row.get(0)?,
        name: row.get(1)?,
        image: row.get(2)?,
        width: row.get(3)?,
        height: row.get(4)?,
        density: row.get(5)?,
        ram_mb: row.get(6)?,
        cores: row.get(7)?,
    })
}

pub fn all() -> anyhow::Result<Vec<Profile>> {
    Ok(db::with(|db| {
        db.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM android_profiles ORDER BY created_at"
        ))?
        .query_map([], read)?
        .collect()
    })?)
}

pub fn get(id: &str) -> anyhow::Result<Profile> {
    db::with(|db| {
        db.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM android_profiles WHERE id = ?"
        ))?
        .query_row([id], read)
        .optional()
    })?
    .ok_or_else(|| anyhow::anyhow!("Ese perfil ya no existe."))
}

pub fn create(mut options: Options) -> anyhow::Result<Profile> {
    options.check()?;
    anyhow::ensure!(
        sdk::has_image(&options.image),
        "Esa versión de Android no está instalada."
    );
    let profile = Profile {
        id: format!("wavyn_{}", uuid::Uuid::new_v4().simple()),
        name: options.name,
        image: options.image,
        width: options.width,
        height: options.height,
        density: options.density,
        ram_mb: options.ram_mb,
        cores: options.cores,
    };
    write_avd(&avd_home(), &profile)?;
    let saved = db::with(|db| {
        db.execute(
            &format!("INSERT INTO android_profiles ({COLUMNS}, created_at) VALUES (?, ?, ?, ?, ?, ?, ?, ?, ?)"),
            params![
                profile.id,
                profile.name,
                profile.image,
                profile.width,
                profile.height,
                profile.density,
                profile.ram_mb,
                profile.cores,
                db::now_ms()
            ],
        )
    });
    if let Err(e) = saved {
        let _ = remove_avd(&avd_home(), &profile.id);
        return Err(e.into());
    }
    Ok(profile)
}

/// Deletes a profile with its apps and their data. It must be stopped.
pub fn delete(id: &str) -> anyhow::Result<()> {
    // Only what is in the list: its id is also the name of the folder that is deleted
    let profile = get(id)?;
    remove_avd(&avd_home(), &profile.id)?;
    db::with(|db| db.execute("DELETE FROM android_profiles WHERE id = ?", [&profile.id]))?;
    Ok(())
}

// ── The files of the AVD ─────────────────────────────────────────────────────────────────────────────────────────────

pub fn avd_home() -> PathBuf {
    super::directory().join("Avd")
}

fn avd_folder(home: &Path, id: &str) -> PathBuf {
    home.join(format!("{id}.avd"))
}

fn write_avd(home: &Path, profile: &Profile) -> anyhow::Result<()> {
    let folder = avd_folder(home, &profile.id);
    std::fs::create_dir_all(&folder)?;
    std::fs::write(folder.join("config.ini"), config(profile)?)?;
    let api = catalog::parse_image(&profile.image).map_or(0, |i| i.api);
    std::fs::write(
        home.join(format!("{}.ini", profile.id)),
        format!(
            "avd.ini.encoding=UTF-8\npath={}\ntarget=android-{api}\n",
            folder.display()
        ),
    )?;
    Ok(())
}

fn remove_avd(home: &Path, id: &str) -> anyhow::Result<()> {
    let folder = avd_folder(home, id);
    if folder.exists() {
        std::fs::remove_dir_all(&folder)?;
    }
    let ini = home.join(format!("{id}.ini"));
    if ini.exists() {
        std::fs::remove_file(ini)?;
    }
    Ok(())
}

/// The config.ini of the AVD. What isn't needed to show an app is off (cameras, microphone), to spend less.
fn config(profile: &Profile) -> anyhow::Result<String> {
    let image = catalog::parse_image(&profile.image)
        .ok_or_else(|| anyhow::anyhow!("Esa versión de Android no es válida."))?;
    let play = image.kind == ImageKind::GooglePlay;
    let orientation = if profile.width > profile.height {
        "landscape"
    } else {
        "portrait"
    };
    let lines = [
        ("avd.ini.encoding", "UTF-8".to_string()),
        ("AvdId", profile.id.clone()),
        ("avd.ini.displayname", profile.id.clone()),
        ("abi.type", "x86_64".into()),
        ("tag.id", image.tag),
        ("PlayStore.enabled", play.to_string()),
        (
            "image.sysdir.1",
            format!("{}\\", profile.image.replace(';', "\\")),
        ),
        ("hw.cpu.arch", "x86_64".into()),
        ("hw.cpu.ncore", profile.cores.to_string()),
        ("hw.ramSize", profile.ram_mb.to_string()),
        ("hw.lcd.width", profile.width.to_string()),
        ("hw.lcd.height", profile.height.to_string()),
        ("hw.lcd.density", profile.density.to_string()),
        ("hw.initialOrientation", orientation.into()),
        ("hw.gpu.enabled", "yes".into()),
        ("hw.gpu.mode", "host".into()),
        ("hw.keyboard", "yes".into()),
        ("hw.mainKeys", "no".into()),
        ("hw.audioInput", "no".into()),
        ("hw.audioOutput", "yes".into()),
        ("hw.camera.back", "none".into()),
        ("hw.camera.front", "none".into()),
        ("hw.sdCard", "no".into()),
        ("showDeviceFrame", "no".into()),
        ("disk.dataPartition.size", "6G".into()),
        ("fastboot.forceColdBoot", "yes".into()),
    ];
    Ok(lines
        .iter()
        .map(|(key, value)| format!("{key}={value}\n"))
        .collect())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn options() -> Options {
        Options {
            name: " Juegos ".into(),
            image: "system-images;android-34;google_apis_playstore;x86_64".into(),
            width: 1920,
            height: 1080,
            density: 320,
            ram_mb: 2048,
            cores: 2,
        }
    }

    #[test]
    fn the_options_are_checked() {
        let mut good = options();
        good.check().unwrap();
        assert_eq!(good.name, "Juegos");
        let bad: [fn(&mut Options); 5] = [
            |o| o.name = "  ".into(),
            |o| o.name = "a\nhw.ramSize=9".into(),
            |o| o.image = "system-images;android-34;..;x86_64".into(),
            |o| o.ram_mb = 64,
            |o| o.width = 100_000,
        ];
        for change in bad {
            let mut options = options();
            change(&mut options);
            assert!(options.check().is_err(), "{options:?}");
        }
    }

    #[test]
    fn the_files_of_the_avd() {
        let home = std::env::temp_dir().join(format!("wavyn-avd-{}", uuid::Uuid::new_v4()));
        let options = options();
        let profile = Profile {
            id: "wavyn_test".into(),
            name: options.name,
            image: options.image,
            width: options.width,
            height: options.height,
            density: options.density,
            ram_mb: options.ram_mb,
            cores: options.cores,
        };
        write_avd(&home, &profile).unwrap();
        let config = std::fs::read_to_string(home.join("wavyn_test.avd/config.ini")).unwrap();
        for line in [
            r"image.sysdir.1=system-images\android-34\google_apis_playstore\x86_64\",
            "PlayStore.enabled=true",
            "hw.ramSize=2048",
            "hw.initialOrientation=landscape",
        ] {
            assert!(config.lines().any(|l| l == line), "{line}");
        }
        remove_avd(&home, "wavyn_test").unwrap();
        assert_eq!(std::fs::read_dir(&home).unwrap().count(), 0);
        std::fs::remove_dir(&home).unwrap();
    }
}
