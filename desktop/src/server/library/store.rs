//! The apps of the library and their history, in the database.

use crate::i18n::tr;
use std::path::PathBuf;

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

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
        google TEXT NOT NULL,
        source TEXT NOT NULL,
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
     certificate, sha256, size, folder, files, icon, google, source, imported_at, updated_at";

/// What it seems to use of Google, which the Android of the app doesn't have. Only a hint: it may work without it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Google {
    #[default]
    None,
    Services,
    /// Purchases or licenses of the Play Store.
    Store,
}

impl Google {
    pub fn of(found: apk::Google) -> Self {
        match found {
            apk::Google { store: true, .. } => Self::Store,
            apk::Google { services: true, .. } => Self::Services,
            _ => Self::None,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::None => "none",
            Self::Services => "services",
            Self::Store => "store",
        }
    }

    fn parse(text: &str) -> Self {
        match text {
            "services" => Self::Services,
            "store" => Self::Store,
            _ => Self::None,
        }
    }
}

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
    pub google: Google,
    /// Where this version came from: file, or the store (`apkmirror`).
    pub source: String,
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

fn json<T: serde::de::DeserializeOwned + Default>(row: &Row, index: usize) -> rusqlite::Result<T> {
    Ok(serde_json::from_str(&row.get::<_, String>(index)?).unwrap_or_default())
}

fn read(row: &Row) -> rusqlite::Result<App> {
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
        google: Google::parse(&row.get::<_, String>(14)?),
        source: row.get(15)?,
        imported_at: row.get(16)?,
        updated_at: row.get(17)?,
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
    find(package)?.ok_or_else(|| anyhow::anyhow!(tr!("droid.desktop.library.notFound")))
}

/// Adds an app or changes its version, keeping when it was added.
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
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16, ?17, ?18)
             ON CONFLICT(package) DO UPDATE SET name = excluded.name, version_name = excluded.version_name,
                version_code = excluded.version_code, min_sdk = excluded.min_sdk, target_sdk = excluded.target_sdk,
                architectures = excluded.architectures, permissions = excluded.permissions,
                certificate = excluded.certificate, sha256 = excluded.sha256, size = excluded.size,
                folder = excluded.folder, files = excluded.files, icon = excluded.icon,
                google = excluded.google, source = excluded.source, updated_at = excluded.updated_at"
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
            app.google.as_str(),
            app.source,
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

/// Its icon is now among its files.
pub fn has_icon(app: &App) -> rusqlite::Result<()> {
    db::with(|db| {
        db.execute(
            "UPDATE apps SET icon = 1 WHERE package = ?1 AND folder = ?2",
            [&app.package, &app.folder],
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
            google: Google::Store,
            source: "file".into(),
            imported_at: version_code,
            updated_at: version_code,
        }
    }

    #[test]
    fn a_new_version_keeps_when_it_was_added() {
        let mut db = Connection::open_in_memory().unwrap();
        db.execute_batch(SCHEMA).unwrap();
        save_in(&mut db, &app(1)).unwrap();
        save_in(&mut db, &app(2)).unwrap();

        let saved = find_in(&db, "org.example.app").unwrap().unwrap();
        assert_eq!((saved.version_code, saved.imported_at), (2, 1));
        assert_eq!(saved.google, Google::Store);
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
