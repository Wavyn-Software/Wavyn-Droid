//! The apps of the library and their history, in the database.

use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use crate::server::android::catalog::ImageKind;
use crate::server::apk;
use crate::server::db;

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS apps (
        package TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        version_name TEXT NOT NULL,
        version_code INTEGER NOT NULL,
        min_sdk INTEGER NOT NULL,
        target_sdk INTEGER NOT NULL,
        architectures TEXT NOT NULL,
        permissions TEXT NOT NULL,
        certificate TEXT NOT NULL,
        sha256 TEXT NOT NULL,
        size INTEGER NOT NULL,
        folder TEXT NOT NULL,
        files TEXT NOT NULL,
        icon INTEGER NOT NULL,
        recommended TEXT NOT NULL,
        kind TEXT,
        source TEXT NOT NULL,
        auto_update INTEGER NOT NULL DEFAULT 1,
        imported_at INTEGER NOT NULL,
        updated_at INTEGER NOT NULL
    );
    CREATE TABLE IF NOT EXISTS app_history (
        id INTEGER PRIMARY KEY,
        package TEXT NOT NULL REFERENCES apps(package) ON DELETE CASCADE,
        at INTEGER NOT NULL,
        event TEXT NOT NULL,
        version_name TEXT NOT NULL,
        version_code INTEGER NOT NULL,
        source TEXT NOT NULL
    );
    CREATE INDEX IF NOT EXISTS app_history_package ON app_history(package, id);";

const COLUMNS: &str = "package, name, version_name, version_code, min_sdk, target_sdk, architectures, permissions, \
     certificate, sha256, size, folder, files, icon, recommended, kind, source, auto_update, imported_at, updated_at";

#[derive(Clone, Debug, Serialize)]
pub struct App {
    pub package: String,
    pub name: String,
    pub version_name: String,
    pub version_code: i64,
    pub min_sdk: u32,
    pub target_sdk: u32,
    /// Empty: it works on any.
    pub architectures: Vec<String>,
    pub permissions: Vec<String>,
    /// The SHA-256 of the certificate it is signed with.
    pub certificate: String,
    /// Of the file that was imported.
    pub sha256: String,
    /// Of its files, in bytes.
    pub size: u64,
    /// Its name in the folder of the package.
    #[serde(skip)]
    pub folder: String,
    /// The APKs, the main one first, and the extra data (OBB).
    #[serde(skip)]
    pub files: Vec<String>,
    pub icon: bool,
    /// The kind of Android that seems right for it.
    pub recommended: ImageKind,
    /// The one the user chose instead.
    pub kind: Option<ImageKind>,
    /// Where this version came from: file or fdroid.
    pub source: String,
    pub auto_update: bool,
    pub imported_at: i64,
    pub updated_at: i64,
}

#[derive(Debug, Serialize)]
pub struct Event {
    pub at: i64,
    /// imported or updated.
    pub event: String,
    pub version_name: String,
    pub version_code: i64,
    pub source: String,
}

impl App {
    pub fn path(&self) -> PathBuf {
        super::directory().join(&self.package).join(&self.folder)
    }
}

/// The apps with only ARM code need the translation of the images with something of Google. Only a hint: the user can change
/// it.
pub fn recommended(app: &apk::App) -> ImageKind {
    let native = |a: &String| a == "x86_64" || a == "x86";
    if app.google.store {
        ImageKind::GooglePlay
    } else if app.google.services
        || (!app.architectures.is_empty() && !app.architectures.iter().any(native))
    {
        ImageKind::GoogleApis
    } else {
        ImageKind::Standard
    }
}

fn json<T: serde::de::DeserializeOwned + Default>(row: &Row, index: usize) -> rusqlite::Result<T> {
    Ok(serde_json::from_str(&row.get::<_, String>(index)?).unwrap_or_default())
}

fn read(row: &Row) -> rusqlite::Result<App> {
    let kind = |text: String| ImageKind::parse(&text);
    Ok(App {
        package: row.get(0)?,
        name: row.get(1)?,
        version_name: row.get(2)?,
        version_code: row.get(3)?,
        min_sdk: row.get(4)?,
        target_sdk: row.get(5)?,
        architectures: json(row, 6)?,
        permissions: json(row, 7)?,
        certificate: row.get(8)?,
        sha256: row.get(9)?,
        size: row.get::<_, i64>(10)? as u64,
        folder: row.get(11)?,
        files: json(row, 12)?,
        icon: row.get(13)?,
        recommended: kind(row.get(14)?).unwrap_or(ImageKind::Standard),
        kind: row.get::<_, Option<String>>(15)?.and_then(kind),
        source: row.get(16)?,
        auto_update: row.get(17)?,
        imported_at: row.get(18)?,
        updated_at: row.get(19)?,
    })
}

pub fn all() -> rusqlite::Result<Vec<App>> {
    db::with(|db| {
        db.prepare_cached(&format!(
            "SELECT {COLUMNS} FROM apps ORDER BY name COLLATE NOCASE"
        ))?
        .query_map([], read)?
        .collect()
    })
}

fn find_in(db: &Connection, package: &str) -> rusqlite::Result<Option<App>> {
    db.prepare_cached(&format!("SELECT {COLUMNS} FROM apps WHERE package = ?1"))?
        .query_row([package], read)
        .optional()
}

pub fn find(package: &str) -> rusqlite::Result<Option<App>> {
    db::with(|db| find_in(db, package))
}

pub fn get(package: &str) -> anyhow::Result<App> {
    find(package)?.ok_or_else(|| anyhow::anyhow!("Esa aplicación no está en la biblioteca."))
}

/// Adds an app or changes its version, keeping what the user chose.
pub fn save(app: &App) -> rusqlite::Result<()> {
    db::with_mut(|db| save_in(db, app))
}

fn save_in(db: &mut Connection, app: &App) -> rusqlite::Result<()> {
    let list = |list: &[String]| serde_json::to_string(list).unwrap_or_else(|_| "[]".into());
    let transaction = db.transaction()?;
    let event = match find_in(&transaction, &app.package)? {
        Some(_) => "updated",
        None => "imported",
    };
    transaction.execute(
        &format!(
            "INSERT INTO apps ({COLUMNS})
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18, ?19, ?20)
             ON CONFLICT(package) DO UPDATE SET name = excluded.name, version_name = excluded.version_name,
                version_code = excluded.version_code, min_sdk = excluded.min_sdk, target_sdk = excluded.target_sdk,
                architectures = excluded.architectures, permissions = excluded.permissions,
                certificate = excluded.certificate, sha256 = excluded.sha256, size = excluded.size,
                folder = excluded.folder, files = excluded.files, icon = excluded.icon,
                recommended = excluded.recommended, source = excluded.source, updated_at = excluded.updated_at"
        ),
        params![
            app.package,
            app.name,
            app.version_name,
            app.version_code,
            app.min_sdk,
            app.target_sdk,
            list(&app.architectures),
            list(&app.permissions),
            app.certificate,
            app.sha256,
            app.size as i64,
            app.folder,
            list(&app.files),
            app.icon,
            app.recommended.as_str(),
            app.kind.map(ImageKind::as_str),
            app.source,
            app.auto_update,
            app.imported_at,
            app.updated_at,
        ],
    )?;
    transaction.execute(
        "INSERT INTO app_history (package, at, event, version_name, version_code, source)
         VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        params![
            app.package,
            app.updated_at,
            event,
            app.version_name,
            app.version_code,
            app.source
        ],
    )?;
    transaction.commit()
}

pub fn set_auto_update(package: &str, enabled: bool) -> rusqlite::Result<()> {
    db::with(|db| {
        db.execute(
            "UPDATE apps SET auto_update = ?2 WHERE package = ?1",
            params![package, enabled],
        )
    })
    .map(|_| ())
}

/// None: the recommended one.
pub fn set_kind(package: &str, kind: Option<ImageKind>) -> rusqlite::Result<()> {
    db::with(|db| {
        db.execute(
            "UPDATE apps SET kind = ?2 WHERE package = ?1",
            params![package, kind.map(ImageKind::as_str)],
        )
    })
    .map(|_| ())
}

pub fn delete(package: &str) -> rusqlite::Result<()> {
    db::with(|db| db.execute("DELETE FROM apps WHERE package = ?1", [package])).map(|_| ())
}

/// What happened with an app, the newest first.
pub fn history(package: &str) -> rusqlite::Result<Vec<Event>> {
    db::with(|db| {
        db.prepare_cached(
            "SELECT at, event, version_name, version_code, source FROM app_history
             WHERE package = ?1 ORDER BY id DESC LIMIT 100",
        )?
        .query_map([package], |row| {
            Ok(Event {
                at: row.get(0)?,
                event: row.get(1)?,
                version_name: row.get(2)?,
                version_code: row.get(3)?,
                source: row.get(4)?,
            })
        })?
        .collect()
    })
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn app(version_code: i64) -> App {
        App {
            package: "org.example.app".into(),
            name: "Ejemplo".into(),
            version_name: format!("1.{version_code}"),
            version_code,
            min_sdk: 24,
            target_sdk: 35,
            architectures: vec!["x86_64".into()],
            permissions: vec!["android.permission.INTERNET".into()],
            certificate: "aa".into(),
            sha256: format!("{version_code}"),
            size: 10,
            folder: version_code.to_string(),
            files: vec!["base.apk".into()],
            icon: false,
            recommended: ImageKind::Standard,
            kind: None,
            source: "file".into(),
            auto_update: true,
            imported_at: version_code,
            updated_at: version_code,
        }
    }

    #[test]
    fn a_new_version_keeps_what_the_user_chose() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        save_in(&mut db, &app(1)).unwrap();
        db.execute("UPDATE apps SET auto_update = 0, kind = 'google_play'", [])
            .unwrap();
        save_in(&mut db, &app(2)).unwrap();

        let saved = find_in(&db, "org.example.app").unwrap().unwrap();
        assert_eq!((saved.version_code, saved.imported_at), (2, 1));
        assert!(!saved.auto_update);
        assert_eq!(saved.kind, Some(ImageKind::GooglePlay));
        assert_eq!(saved.architectures, ["x86_64"]);
        let events: Vec<String> = db
            .prepare("SELECT event FROM app_history ORDER BY id")
            .unwrap()
            .query_map([], |r| r.get(0))
            .unwrap()
            .collect::<Result<_, _>>()
            .unwrap();
        assert_eq!(events, ["imported", "updated"]);
    }
}
