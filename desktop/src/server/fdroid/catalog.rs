//! Searching in the catalog, and the version of each app for this computer.

use rusqlite::{Connection, OptionalExtension, Row, params};
use serde::Serialize;

use super::index::{self, search_text};

const PAGE: u32 = 48;

#[derive(Serialize)]
pub struct Summary {
    pub package: String,
    pub name: String,
    pub summary: String,
    pub icon: Option<String>,
}

#[derive(Serialize)]
pub struct Results {
    pub apps: Vec<Summary>,
    pub total: u32,
    pub pages: u32,
}

/// What an id is called: a category or a warning.
#[derive(Serialize)]
pub struct Named {
    pub id: String,
    pub name: String,
}

#[derive(Serialize)]
pub struct Details {
    #[serde(flatten)]
    pub app: Summary,
    pub description: String,
    pub author: Option<String>,
    pub license: Option<String>,
    pub website: Option<String>,
    pub source_code: Option<String>,
    pub updated_at: i64,
    /// None: none of its versions works on this computer, or they aren't of the developer of the one there is.
    pub version: Option<Version>,
    /// What F-Droid warns about that version.
    pub warnings: Vec<Named>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub struct Version {
    pub version_code: i64,
    pub version_name: String,
    pub size: u64,
    pub architectures: Vec<String>,
    #[serde(skip)]
    pub file: String,
    #[serde(skip)]
    pub sha256: String,
    #[serde(skip)]
    pub warnings: Vec<String>,
    #[serde(skip)]
    pub beta: bool,
}

/// How well it works on Android of x86_64; None: it doesn't. The code of ARM is translated by the images with Google.
fn rank(architectures: &[String]) -> Option<u8> {
    let has = |name: &str| architectures.iter().any(|a| a == name);
    if architectures.is_empty() || has("x86_64") {
        Some(0)
    } else if has("x86") {
        Some(1)
    } else if has("arm64-v8a") {
        Some(2)
    } else {
        None
    }
}

/// The newest one that works. Many apps come in a file for each architecture, with the same name of version and different
/// codes: of those, the one that works best.
fn choose(versions: Vec<Version>) -> Option<Version> {
    let versions: Vec<(u8, Version)> = versions
        .into_iter()
        .filter(|v| !v.beta)
        .filter_map(|v| Some((rank(&v.architectures)?, v)))
        .collect();
    let newest = versions
        .iter()
        .max_by_key(|(_, v)| v.version_code)?
        .1
        .version_name
        .clone();
    versions
        .into_iter()
        .filter(|(_, v)| v.version_name == newest)
        .min_by_key(|(rank, v)| (*rank, std::cmp::Reverse(v.version_code)))
        .map(|(_, v)| v)
}

fn json(row: &Row, index: usize) -> rusqlite::Result<Vec<String>> {
    Ok(serde_json::from_str(&row.get::<_, String>(index)?).unwrap_or_default())
}

/// The version of an app for this computer, among the ones signed with that certificate.
fn version_in(db: &Connection, package: &str, signer: &str) -> rusqlite::Result<Option<Version>> {
    let versions = db
        .prepare_cached(
            "SELECT version_code, version_name, size, architectures, file, sha256, warnings, beta FROM versions
             WHERE package = ?1 AND signer = ?2",
        )?
        .query_map(params![package, signer], |row| {
            Ok(Version {
                version_code: row.get(0)?,
                version_name: row.get(1)?,
                size: row.get::<_, i64>(2)? as u64,
                architectures: json(row, 3)?,
                file: row.get(4)?,
                sha256: row.get(5)?,
                warnings: json(row, 6)?,
                beta: row.get(7)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()?;
    Ok(choose(versions))
}

/// For the apps of the library: `certificate` is the one of the version there is.
pub fn version(package: &str, certificate: Option<&str>) -> anyhow::Result<Option<Version>> {
    let found = index::with(|db| {
        let signer = match certificate {
            Some(certificate) => Some(certificate.to_string()),
            None => preferred_signer(db, package)?,
        };
        match signer {
            Some(signer) => version_in(db, package, &signer),
            None => Ok(None),
        }
    })?;
    Ok(found.flatten())
}

/// The certificate for an app that isn't in the library.
fn preferred_signer(db: &Connection, package: &str) -> rusqlite::Result<Option<String>> {
    db.query_row(
        "SELECT coalesce(signer, (SELECT signer FROM versions v WHERE v.package = a.package ORDER BY version_code DESC LIMIT 1))
         FROM apps a WHERE package = ?1",
        [package],
        |row| row.get(0),
    )
    .optional()
    .map(Option::flatten)
}

pub fn name(package: &str) -> anyhow::Result<Option<String>> {
    Ok(index::with(|db| {
        db.query_row("SELECT name FROM apps WHERE package = ?1", [package], |r| {
            r.get(0)
        })
        .optional()
    })?
    .flatten())
}

fn summary(row: &Row) -> rusqlite::Result<Summary> {
    Ok(Summary {
        package: row.get(0)?,
        name: row.get(1)?,
        summary: row.get(2)?,
        icon: row.get(3)?,
    })
}

/// The apps with that text (every word of it) and category, 48 at a time; the ones with it in the name, first.
pub fn search(text: &str, category: &str, page: u32) -> anyhow::Result<Results> {
    let found = index::with(|db| search_in(db, text, category, page))?;
    Ok(found.unwrap_or(Results {
        apps: Vec::new(),
        total: 0,
        pages: 0,
    }))
}

fn search_in(db: &Connection, text: &str, category: &str, page: u32) -> rusqlite::Result<Results> {
    let text = search_text(text.trim());
    let words = serde_json::to_string(&text.split_whitespace().collect::<Vec<_>>())
        .unwrap_or_else(|_| "[]".into());
    const WHERE: &str = "FROM apps a WHERE NOT EXISTS (
            SELECT 1 FROM json_each(?1) w WHERE instr(a.search_name, w.value) = 0 AND instr(a.search_text, w.value) = 0
        ) AND (?2 = '' OR EXISTS (SELECT 1 FROM categories c WHERE c.category = ?2 AND c.package = a.package))";
    let total: u32 = db
        .prepare_cached(&format!("SELECT count(*) {WHERE}"))?
        .query_row(params![words, category], |row| row.get(0))?;
    let apps = db
        .prepare_cached(&format!(
            "SELECT package, name, summary, icon {WHERE}
             ORDER BY CASE WHEN ?3 = '' THEN 0 WHEN search_name = ?3 THEN 0 WHEN instr(search_name, ?3) = 1 THEN 1
                WHEN instr(search_name, ?3) > 0 THEN 2 ELSE 3 END, updated_at DESC, package
             LIMIT ?4 OFFSET ?5"
        ))?
        .query_map(
            params![words, category, text, PAGE, page.saturating_sub(1).saturating_mul(PAGE)],
            summary,
        )?
        .collect::<rusqlite::Result<_>>()?;
    Ok(Results {
        apps,
        total,
        pages: total.div_ceil(PAGE),
    })
}

/// The ones with some app.
pub fn categories() -> anyhow::Result<Vec<Named>> {
    let mut found = index::with(|db| {
        db.prepare_cached(
            "SELECT id, name FROM names WHERE kind = 'category' AND id IN (SELECT category FROM categories)",
        )?
        .query_map([], |row| {
            Ok(Named {
                id: row.get(0)?,
                name: row.get(1)?,
            })
        })?
        .collect::<rusqlite::Result<Vec<_>>>()
    })?
    .unwrap_or_default();
    found.sort_by_cached_key(|category| search_text(&category.name));
    Ok(found)
}

pub fn details(package: &str, certificate: Option<&str>) -> anyhow::Result<Option<Details>> {
    let version = version(package, certificate)?;
    let found = index::with(|db| {
        let mut warnings = Vec::new();
        for id in version.iter().flat_map(|v| &v.warnings) {
            let name = db
                .query_row(
                    "SELECT name FROM names WHERE kind = 'warning' AND id = ?1",
                    [id],
                    |row| row.get(0),
                )
                .optional()?;
            warnings.push(Named {
                name: name.unwrap_or_else(|| id.clone()),
                id: id.clone(),
            });
        }
        db.query_row(
            "SELECT package, name, summary, icon, description, author, license, website, source_code, updated_at
             FROM apps WHERE package = ?1",
            [package],
            |row| {
                Ok(Details {
                    app: summary(row)?,
                    description: row.get(4)?,
                    author: row.get(5)?,
                    license: row.get(6)?,
                    website: row.get(7)?,
                    source_code: row.get(8)?,
                    updated_at: row.get(9)?,
                    version,
                    warnings,
                })
            },
        )
        .optional()
    })?;
    Ok(found.flatten())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_version(code: i64, name: &str, architectures: &[&str]) -> Version {
        Version {
            version_code: code,
            version_name: name.into(),
            size: 1,
            architectures: architectures.iter().map(|a| a.to_string()).collect(),
            file: "/a.apk".into(),
            sha256: "00".into(),
            warnings: Vec::new(),
            beta: false,
        }
    }

    #[test]
    fn the_version_for_this_computer() {
        let versions = vec![
            a_version(204, "2", &["arm64-v8a"]),
            a_version(203, "2", &["x86_64"]),
            a_version(202, "2", &["armeabi-v7a"]),
            a_version(104, "1", &[]),
        ];
        assert_eq!(choose(versions.clone()).unwrap().version_code, 203);
        // Without one of its own, the one that is translated
        assert_eq!(choose(vec![versions[0].clone()]).unwrap().version_code, 204);
        assert!(choose(vec![versions[2].clone()]).is_none());
        let mut beta = a_version(300, "3", &[]);
        beta.beta = true;
        assert!(choose(vec![beta]).is_none());
    }

    #[test]
    fn an_index_is_read_and_searched() {
        let signer = "ab".repeat(32);
        let version = |code: i64, hash: &str| {
            serde_json::json!({
                "added": 1, "file": { "name": format!("/org.example.app_{code}.apk"), "sha256": hash, "size": 5 },
                "manifest": { "versionName": format!("1.{code}"), "versionCode": code,
                    "usesSdk": { "minSdkVersion": 24 }, "signer": { "sha256": [signer] } },
                "antiFeatures": { "Ads": { "en-US": "reason" } }
            })
        };
        let index = serde_json::json!({
            "repo": { "timestamp": 7, "categories": { "Radio": { "name": { "en-US": "Radio", "es": "La radio" } } },
                "antiFeatures": { "Ads": { "name": { "es": "Anuncios" } } } },
            "packages": {
                "org.example.app": {
                    "metadata": { "name": { "en-US": "Player", "es": "Reproductor de Música" }, "categories": ["Radio"],
                        "sourceCode": "javascript:alert(1)", "preferredSigner": signer, "lastUpdated": 3 },
                    "versions": { "a": version(1, &"1".repeat(64)), "b": version(2, &"2".repeat(64)) }
                },
                "../bad": { "metadata": {}, "versions": { "a": version(1, &"3".repeat(64)) } }
            }
        });
        let path = std::env::temp_dir().join(format!("wavyn-{}.db", uuid::Uuid::new_v4()));
        assert_eq!(
            index::build(index.to_string().as_bytes(), &path).unwrap(),
            1
        );
        assert!(index::build(&b"{\"packages\": {\"a"[..], &path.with_extension("bad")).is_err());

        let db = Connection::open(&path).unwrap();
        let count = |text: &str, category: &str| search_in(&db, text, category, 1).unwrap().total;
        assert_eq!(count("musica reproductor", ""), 1);
        assert_eq!(count("musica nada", ""), 0);
        assert_eq!(count("100% _", ""), 0);
        assert_eq!((count("", "Radio"), count("", "Otra")), (1, 0));
        assert_eq!(
            preferred_signer(&db, "org.example.app").unwrap(),
            Some(signer.clone())
        );
        let found = version_in(&db, "org.example.app", &signer)
            .unwrap()
            .unwrap();
        assert_eq!(
            (found.version_code, found.warnings),
            (2, vec!["Ads".to_string()])
        );
        assert_eq!(version_in(&db, "org.example.app", "cd").unwrap(), None);
        let source: Option<String> = db
            .query_row("SELECT source_code FROM apps", [], |r| r.get(0))
            .unwrap();
        assert_eq!(source, None);
        drop(db);
        let _ = std::fs::remove_file(&path);
        let _ = std::fs::remove_file(path.with_extension("bad"));
    }
}
