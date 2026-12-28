//! The index of F-Droid (index-v2.json): 80 MB with every app and version. It is read as a stream, one app at a time, into
//! a database that can always be made again (%LOCALAPPDATA%\Wavyn-Droid\catalog.db): it never is whole in memory.

use std::collections::{BTreeMap, HashMap};
use std::fmt;
use std::fs::{self, File};
use std::io::{BufReader, Write};
use std::path::{Path, PathBuf};
use std::sync::{LazyLock, Mutex};
use std::time::Duration;

use anyhow::Context;
use futures_util::StreamExt;
use futures_util::stream::FuturesUnordered;
use rusqlite::{Connection, OpenFlags, params};
use serde::de::{DeserializeSeed, IgnoredAny, MapAccess, Visitor};
use serde::{Deserialize, Deserializer, Serialize};
use sha2::{Digest, Sha256};

use super::{REPOSITORY, signed};
use crate::server::android::{self, catalog::hex};
use crate::server::db::now_ms;

const MAX_INDEX: u64 = 512 * 1024 * 1024;
/// How long an index is used without asking whether there is a newer one.
const FRESH_MS: i64 = 6 * 60 * 60 * 1000;
/// Changing it makes the database again.
const SCHEMA_VERSION: i64 = 1;
const ENTRY_TIMEOUT: Duration = Duration::from_secs(4);

/// Some of the official mirrors, for the first time; then, the ones the index says.
const MIRRORS: [&str; 4] = [
    "https://mirror.init7.net/fdroid/repo",
    "https://ftp.fau.de/fdroid/repo",
    "https://fdroid.tetaneutral.net/fdroid/repo",
    "https://plug-mirror.rcac.purdue.edu/fdroid/repo",
];

const SCHEMA: &str = "CREATE TABLE metadata (key TEXT PRIMARY KEY, value TEXT NOT NULL);
    CREATE TABLE names (kind TEXT NOT NULL, id TEXT NOT NULL, name TEXT NOT NULL, PRIMARY KEY (kind, id));
    CREATE TABLE apps (
        package TEXT PRIMARY KEY,
        name TEXT NOT NULL,
        summary TEXT NOT NULL,
        description TEXT NOT NULL,
        icon TEXT,
        author TEXT,
        license TEXT,
        website TEXT,
        source_code TEXT,
        signer TEXT,
        updated_at INTEGER NOT NULL,
        search_name TEXT NOT NULL,
        search_text TEXT NOT NULL
    ) WITHOUT ROWID;
    CREATE TABLE categories (category TEXT NOT NULL, package TEXT NOT NULL, PRIMARY KEY (category, package)) WITHOUT ROWID;
    CREATE TABLE versions (
        package TEXT NOT NULL,
        sha256 TEXT NOT NULL,
        version_code INTEGER NOT NULL,
        version_name TEXT NOT NULL,
        file TEXT NOT NULL,
        size INTEGER NOT NULL,
        signer TEXT NOT NULL,
        architectures TEXT NOT NULL,
        warnings TEXT NOT NULL,
        beta INTEGER NOT NULL,
        PRIMARY KEY (package, sha256)
    ) WITHOUT ROWID;";

// ── The format ───────────────────────────────────────────────────────────────────────────────────────────────────────

type Localized<T> = BTreeMap<String, T>;

/// In Spanish, in English or in any other.
fn localized<T>(mut texts: Localized<T>) -> Option<T> {
    for language in ["es-ES", "es", "es-419", "es-US", "en-US", "en"] {
        if let Some(text) = texts.remove(language) {
            return Some(text);
        }
    }
    texts.into_values().next()
}

#[derive(Deserialize)]
struct RemoteFile {
    name: String,
    #[serde(default)]
    sha256: String,
    #[serde(default)]
    size: u64,
}

#[derive(Deserialize)]
struct Entry {
    timestamp: i64,
    index: RemoteFile,
}

#[derive(Default, Deserialize)]
struct Named {
    #[serde(default)]
    name: Localized<String>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Repo {
    timestamp: i64,
    mirrors: Vec<Mirror>,
    categories: HashMap<String, Named>,
    anti_features: HashMap<String, Named>,
}

#[derive(Deserialize)]
struct Mirror {
    url: String,
}

#[derive(Deserialize)]
struct Package {
    metadata: Metadata,
    #[serde(default)]
    versions: HashMap<String, Version>,
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct Metadata {
    name: Localized<String>,
    summary: Localized<String>,
    description: Localized<String>,
    icon: Localized<RemoteFile>,
    categories: Vec<String>,
    author_name: Option<String>,
    license: Option<String>,
    web_site: Option<String>,
    source_code: Option<String>,
    preferred_signer: Option<String>,
    last_updated: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Version {
    file: RemoteFile,
    manifest: Manifest,
    #[serde(default)]
    anti_features: HashMap<String, IgnoredAny>,
    #[serde(default)]
    release_channels: Vec<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Manifest {
    #[serde(default)]
    version_name: String,
    version_code: i64,
    #[serde(default)]
    signer: Signer,
    #[serde(default)]
    nativecode: Vec<String>,
}

#[derive(Default, Deserialize)]
struct Signer {
    #[serde(default)]
    sha256: Vec<String>,
}

/// Without accents or capital letters, to search.
pub fn search_text(text: &str) -> String {
    text.chars()
        .flat_map(char::to_lowercase)
        .map(|c| match c {
            'á' | 'à' | 'ä' | 'â' | 'ã' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' | 'õ' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ñ' => 'n',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Only links to the web: they are opened from the page.
fn link(url: Option<String>) -> Option<String> {
    url.filter(|url| url.starts_with("https://") || url.starts_with("http://"))
}

fn is_file(path: &str) -> bool {
    path.starts_with('/') && !path.contains("..") && !path.contains(['\\', '?', '#'])
}

struct Writer<'a> {
    db: &'a Connection,
    apps: usize,
    timestamp: i64,
}

impl Writer<'_> {
    fn repo(&mut self, repo: Repo) -> rusqlite::Result<()> {
        self.timestamp = repo.timestamp;
        // The rest are for Tor. F-Droid itself takes seconds to serve each file: it is only used when a mirror fails
        let mirrors: Vec<String> = repo
            .mirrors
            .into_iter()
            .map(|mirror| mirror.url.trim_end_matches('/').to_string())
            .filter(|url| url.starts_with("https://") && url != REPOSITORY)
            .collect();
        self.db.execute(
            "INSERT INTO metadata (key, value) VALUES ('mirrors', ?1)",
            [serde_json::to_string(&mirrors).unwrap_or_default()],
        )?;
        let mut insert = self
            .db
            .prepare_cached("INSERT OR REPLACE INTO names (kind, id, name) VALUES (?1, ?2, ?3)")?;
        for (kind, names) in [
            ("category", repo.categories),
            ("warning", repo.anti_features),
        ] {
            for (id, named) in names {
                let name = localized(named.name).unwrap_or_else(|| id.clone());
                insert.execute(params![kind, id, name])?;
            }
        }
        Ok(())
    }

    fn package(&mut self, id: &str, package: Package) -> rusqlite::Result<()> {
        if !crate::server::apk::is_package_name(id) {
            return Ok(());
        }
        let mut saved = 0;
        for version in package.versions.into_values() {
            // With several signers there is no single certificate to compare with
            let [signer] = &version.manifest.signer.sha256[..] else {
                continue;
            };
            if !is_file(&version.file.name) || version.file.sha256.len() != 64 {
                continue;
            }
            let warnings: Vec<&String> = version.anti_features.keys().collect();
            saved += self
                .db
                .prepare_cached(
                    "INSERT OR REPLACE INTO versions (package, sha256, version_code, version_name, file, size, signer,
                        architectures, warnings, beta) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10)",
                )?
                .execute(params![
                    id,
                    version.file.sha256,
                    version.manifest.version_code,
                    version.manifest.version_name,
                    version.file.name,
                    version.file.size as i64,
                    signer,
                    serde_json::to_string(&version.manifest.nativecode).unwrap_or_default(),
                    serde_json::to_string(&warnings).unwrap_or_default(),
                    !version.release_channels.is_empty(),
                ])?;
        }
        if saved == 0 {
            return Ok(());
        }
        let metadata = package.metadata;
        let name = localized(metadata.name).unwrap_or_else(|| id.to_string());
        let summary = localized(metadata.summary).unwrap_or_default();
        let icon = localized(metadata.icon)
            .map(|file| file.name)
            .filter(|name| is_file(name));
        self.db
            .prepare_cached(
                "INSERT OR REPLACE INTO apps (package, name, summary, description, icon, author, license, website,
                    source_code, signer, updated_at, search_name, search_text)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            )?
            .execute(params![
                id,
                name,
                summary,
                localized(metadata.description).unwrap_or_default(),
                icon,
                metadata.author_name,
                metadata.license,
                link(metadata.web_site),
                link(metadata.source_code),
                metadata.preferred_signer,
                metadata.last_updated,
                search_text(&name),
                search_text(&format!("{summary} {id}")),
            ])?;
        for category in metadata.categories {
            self.db
                .prepare_cached(
                    "INSERT OR IGNORE INTO categories (category, package) VALUES (?1, ?2)",
                )?
                .execute(params![category, id])?;
        }
        self.apps += 1;
        Ok(())
    }
}

/// The whole document: {"repo": …, "packages": {…}}.
impl<'de> DeserializeSeed<'de> for &mut Writer<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for &mut Writer<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("the index of a repository")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some(key) = map.next_key::<String>()? {
            match key.as_str() {
                "repo" => {
                    let repo = map.next_value()?;
                    self.repo(repo).map_err(serde::de::Error::custom)?;
                }
                "packages" => map.next_value_seed(Packages(&mut *self))?,
                _ => {
                    map.next_value::<IgnoredAny>()?;
                }
            }
        }
        Ok(())
    }
}

struct Packages<'a, 'b>(&'a mut Writer<'b>);

impl<'de> DeserializeSeed<'de> for Packages<'_, '_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, deserializer: D) -> Result<(), D::Error> {
        deserializer.deserialize_map(self)
    }
}

impl<'de> Visitor<'de> for Packages<'_, '_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
        f.write_str("the apps by their package")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        while let Some((id, package)) = map.next_entry::<String, Package>()? {
            self.0
                .package(&id, package)
                .map_err(serde::de::Error::custom)?;
        }
        Ok(())
    }
}

/// Makes the database from an index. It answers how many apps there are.
pub fn build(index: impl std::io::Read, target: &Path) -> anyhow::Result<usize> {
    let _ = fs::remove_file(target);
    let mut db = Connection::open(target)?;
    // If it fails halfway it is thrown away: it needs no journal
    db.pragma_update_and_check(None, "journal_mode", "OFF", |_| Ok(()))?;
    db.pragma_update(None, "synchronous", "OFF")?;
    db.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    db.execute_batch(SCHEMA)?;
    let transaction = db.transaction()?;
    let mut writer = Writer {
        db: &transaction,
        apps: 0,
        timestamp: 0,
    };
    let mut json = serde_json::Deserializer::from_reader(index);
    writer
        .deserialize(&mut json)
        .context("El índice no es válido.")?;
    let (apps, timestamp) = (writer.apps, writer.timestamp);
    anyhow::ensure!(apps > 0, "El índice no tiene aplicaciones.");
    transaction.execute(
        "INSERT INTO metadata (key, value) VALUES ('timestamp', ?1)",
        [timestamp.to_string()],
    )?;
    transaction.commit()?;
    db.close().map_err(|(_, e)| e)?;
    Ok(apps)
}

// ── Keeping it up to date ────────────────────────────────────────────────────────────────────────────────────────────

#[derive(Clone, Debug, Default, Serialize)]
pub struct State {
    pub refreshing: bool,
    /// Of the index, in ms: when F-Droid made it.
    pub timestamp: Option<i64>,
    /// The fastest official copy of the repository.
    pub mirror: Option<String>,
    pub error: Option<String>,
    #[serde(skip)]
    checked_at: i64,
}

static STATE: LazyLock<Mutex<State>> = LazyLock::new(Mutex::default);
static DB: Mutex<Option<Connection>> = Mutex::new(None);

fn path() -> PathBuf {
    android::directory().join("catalog.db")
}

/// Runs `run` with the catalog. None if there is none yet.
pub fn with<R>(run: impl FnOnce(&Connection) -> rusqlite::Result<R>) -> anyhow::Result<Option<R>> {
    let mut guard = DB.lock().unwrap_or_else(|e| e.into_inner());
    if guard.is_none() {
        *guard = open();
    }
    guard.as_ref().map(run).transpose().map_err(Into::into)
}

fn open() -> Option<Connection> {
    let path = path();
    if !path.is_file() {
        return None;
    }
    let db = Connection::open_with_flags(
        path,
        OpenFlags::SQLITE_OPEN_READ_ONLY | OpenFlags::SQLITE_OPEN_NO_MUTEX,
    )
    .ok()?;
    let version: i64 = db
        .query_row("PRAGMA user_version", [], |row| row.get(0))
        .ok()?;
    (version == SCHEMA_VERSION).then_some(db)
}

fn stored(key: &str) -> Option<String> {
    with(|db| {
        db.query_row("SELECT value FROM metadata WHERE key = ?1", [key], |row| {
            row.get(0)
        })
    })
    .ok()
    .flatten()
}

fn stored_timestamp() -> Option<i64> {
    stored("timestamp")?.parse().ok()
}

/// The newest entry of the servers that answer, and the fastest mirror with it. Only what F-Droid signed counts, so any of
/// them will do: f-droid.org itself often takes too long.
async fn newest_entry() -> anyhow::Result<(Entry, Option<String>)> {
    let mirrors = stored("mirrors")
        .and_then(|text| serde_json::from_str::<Vec<String>>(&text).ok())
        .filter(|mirrors| !mirrors.is_empty())
        .unwrap_or_else(|| MIRRORS.map(String::from).to_vec());
    let mut answers: FuturesUnordered<_> = mirrors
        .into_iter()
        .chain([REPOSITORY.to_string()])
        .map(|source| async move { (fetch_entry(&source).await, source) })
        .collect();
    let mut newest: Option<(Entry, Option<String>)> = None;
    while let Some((answer, source)) = answers.next().await {
        let entry = match answer {
            Ok(entry) => entry,
            Err(e) => {
                tracing::debug!("[Catálogo] {source}: {e:#}");
                continue;
            }
        };
        let mirror = (source != REPOSITORY).then_some(source);
        match &mut newest {
            // They come in the order they answer
            Some((best, fastest)) if entry.timestamp == best.timestamp => {
                if fastest.is_none() {
                    *fastest = mirror;
                }
            }
            Some((best, _)) if entry.timestamp < best.timestamp => {}
            _ => newest = Some((entry, mirror)),
        }
    }
    newest.context("No se puede conectar con F-Droid. Comprueba tu conexión.")
}

async fn fetch_entry(source: &str) -> anyhow::Result<Entry> {
    let jar = http()
        .get(format!("{source}/entry.jar"))
        .timeout(ENTRY_TIMEOUT)
        .send()
        .await?
        .error_for_status()?
        .bytes()
        .await?;
    Ok(serde_json::from_slice(&signed::entry(&jar)?)?)
}

/// Where to download from, in order.
pub fn sources() -> Vec<String> {
    let mirror = STATE
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .mirror
        .clone();
    mirror.into_iter().chain([REPOSITORY.to_string()]).collect()
}

pub fn state() -> State {
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner()).clone();
    state.timestamp = stored_timestamp();
    state
}

/// The index comes compressed (25 MB of 80).
fn http() -> &'static reqwest::Client {
    static CLIENT: LazyLock<reqwest::Client> = LazyLock::new(|| {
        reqwest::Client::builder()
            .user_agent(concat!("Wavyn-Droid/", env!("WAVYN_VERSION")))
            .connect_timeout(Duration::from_secs(15))
            .read_timeout(Duration::from_secs(20))
            .gzip(true)
            .build()
            .expect("http client")
    });
    &CLIENT
}

/// Brings the catalog up to date if it was checked long ago (or `force`). Only one at a time: the others wait for it.
pub async fn refresh(force: bool) -> anyhow::Result<()> {
    static ONE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());
    let asked_at = now_ms();
    let _one = ONE.lock().await;
    let (checked_at, failed) = {
        let state = STATE.lock().unwrap_or_else(|e| e.into_inner());
        (state.checked_at, state.error.is_some())
    };
    let age = now_ms() - checked_at;
    if checked_at >= asked_at || (!force && !failed && (0..FRESH_MS).contains(&age)) {
        return Ok(());
    }
    STATE.lock().unwrap_or_else(|e| e.into_inner()).refreshing = true;
    let result = download().await;
    let mut state = STATE.lock().unwrap_or_else(|e| e.into_inner());
    state.refreshing = false;
    state.checked_at = now_ms();
    state.error = result.as_ref().err().map(|e| format!("{e:#}"));
    result
}

async fn download() -> anyhow::Result<()> {
    let (entry, mirror) = newest_entry().await?;
    STATE.lock().unwrap_or_else(|e| e.into_inner()).mirror = mirror;
    // An older one than the one there is would hide updates
    if stored_timestamp().is_some_and(|stored| entry.timestamp <= stored) {
        return Ok(());
    }
    anyhow::ensure!(
        is_file(&entry.index.name) && entry.index.size <= MAX_INDEX,
        "La respuesta de F-Droid no es válida"
    );

    let folder = android::directory();
    fs::create_dir_all(&folder)?;
    let json = folder.join("catalog.json.part");
    let new = folder.join("catalog.db.part");
    let result = async {
        let mut result = Ok(());
        for source in sources() {
            result = fetch_index(&source, &entry, &json).await;
            match &result {
                Ok(()) => break,
                Err(e) => tracing::warn!("[Catálogo] {source}: {e:#}"),
            }
        }
        result?;
        let (from, to) = (json.clone(), new.clone());
        let apps =
            tokio::task::spawn_blocking(move || build(BufReader::new(File::open(from)?), &to))
                .await??;
        {
            // Closed while it is replaced
            let mut guard = DB.lock().unwrap_or_else(|e| e.into_inner());
            *guard = None;
            fs::rename(&new, path())?;
        }
        tracing::info!("[Catálogo] {apps} aplicaciones de F-Droid.");
        Ok(())
    }
    .await;
    let _ = fs::remove_file(&json);
    let _ = fs::remove_file(&new);
    result
}

/// The index, whole and checked.
async fn fetch_index(source: &str, entry: &Entry, target: &Path) -> anyhow::Result<()> {
    let response = http()
        .get(format!("{source}{}", entry.index.name))
        .send()
        .await
        .and_then(reqwest::Response::error_for_status)
        .context("No se puede descargar el catálogo")?;
    let mut file = File::create(target)?;
    let mut hash = Sha256::new();
    let mut size = 0;
    let mut body = response.bytes_stream();
    while let Some(chunk) = body.next().await {
        let chunk = chunk.context("Se ha cortado la descarga del catálogo")?;
        size += chunk.len() as u64;
        anyhow::ensure!(
            size <= entry.index.size,
            "El catálogo descargado está dañado."
        );
        hash.update(&chunk);
        file.write_all(&chunk)?;
    }
    anyhow::ensure!(
        hex(&hash.finalize()) == entry.index.sha256,
        "El catálogo descargado está dañado."
    );
    Ok(())
}
