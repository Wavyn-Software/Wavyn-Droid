//! The screen of the Android: a phone or a tablet, upright or on its side, chosen for each app.
//!
//! The screen of the virtual machine is a square (`machine::Graphics::side`) with the one of the device in the middle, so it changes without
//! starting Android again. The page shows only that part (src/components/Android/AndroidScreen.tsx).

use rusqlite::{OptionalExtension, params};
use serde::{Deserialize, Serialize};

use crate::server::db;

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS app_screens (
        package TEXT PRIMARY KEY REFERENCES apps(package) ON DELETE CASCADE,
        screen TEXT NOT NULL
    );";

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Device {
    #[default]
    Phone,
    Tablet,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Screen {
    pub device: Device,
    pub landscape: bool,
}

impl Screen {
    /// In a square with this side.
    pub fn size(self, side: u32) -> (u32, u32) {
        let short = match self.device {
            Device::Phone => side * 9 / 16,
            Device::Tablet => side * 10 / 16,
        };
        if self.landscape {
            (side, short)
        } else {
            (short, side)
        }
    }

    /// The commands that leave Android with this screen, whatever the app asks for.
    pub fn commands(self, side: u32) -> String {
        let (width, height) = self.size(side);
        let density = match self.device {
            Device::Phone => side / 4,
            Device::Tablet => side / 6,
        };
        format!(
            "wm size {width}x{height}; wm density {density}; wm user-rotation lock 0; \
             wm fixed-to-user-rotation enabled"
        )
    }
}

pub fn of(package: &str) -> rusqlite::Result<Screen> {
    let saved: Option<String> = db::with(|db| {
        db.prepare_cached("SELECT screen FROM app_screens WHERE package = ?1")?
            .query_row([package], |row| row.get(0))
            .optional()
    })?;
    Ok(saved
        .and_then(|text| serde_json::from_str(&text).ok())
        .unwrap_or_default())
}

pub fn save(package: &str, screen: Screen) -> rusqlite::Result<()> {
    let text = serde_json::to_string(&screen).unwrap_or_default();
    db::with(|db| {
        db.execute(
            "INSERT INTO app_screens (package, screen) VALUES (?1, ?2)
             ON CONFLICT(package) DO UPDATE SET screen = excluded.screen",
            params![package, text],
        )
    })
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_always_fits_in_the_square() {
        for device in [Device::Phone, Device::Tablet] {
            for landscape in [false, true] {
                let (width, height) = Screen { device, landscape }.size(1600);
                assert!(width <= 1600 && height <= 1600);
                assert_eq!(width > height, landscape);
            }
        }
        assert_eq!(Screen::default().size(1920), (1080, 1920));
    }
}
