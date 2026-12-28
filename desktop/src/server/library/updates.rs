//! The new versions of the apps downloaded from APKMirror. It publishes a feed (RSS) of each app with its versions: the
//! app only reads that, and the user downloads the new one from its page, as the first time.

use crate::i18n::tr;
use std::collections::HashMap;
use std::time::Duration;

use rusqlite::params;
use serde::Serialize;

use super::{apkmirror, store};
use crate::server::{db, http, settings};

pub const SCHEMA: &str = "CREATE TABLE IF NOT EXISTS app_updates (
        package TEXT PRIMARY KEY REFERENCES apps(package) ON DELETE CASCADE,
        page TEXT NOT NULL,
        version_name TEXT,
        url TEXT
    );";

/// After opening the app, to not get in the way of its start.
const FIRST: Duration = Duration::from_secs(60);
const EVERY: Duration = Duration::from_secs(12 * 60 * 60);
/// Between two feeds: what the robots.txt of the store asks for.
const PAUSE: Duration = Duration::from_secs(3);

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Update {
    pub version_name: String,
    /// The page to download it from.
    pub url: String,
}

/// The page of the app in APKMirror (/apk/<developer>/<app>/) from any address inside it.
pub fn page(address: &str) -> Option<String> {
    if !apkmirror::contains(address) {
        return None;
    }
    let url = reqwest::Url::parse(address).ok()?;
    let mut path = url.path_segments()?;
    if path.next() != Some("apk") {
        return None;
    }
    let (developer, app) = (path.next()?, path.next()?);
    (!developer.is_empty() && !app.is_empty())
        .then(|| format!("https://www.apkmirror.com/apk/{developer}/{app}/"))
}

/// Where to look for the new versions of an app.
pub fn remember(package: &str, page: &str) -> rusqlite::Result<()> {
    db::with(|db| {
        db.execute(
            "INSERT INTO app_updates (package, page) VALUES (?1, ?2)
             ON CONFLICT(package) DO UPDATE SET page = excluded.page, version_name = NULL, url = NULL
             WHERE page <> excluded.page",
            params![package, page],
        )
    })
    .map(|_| ())
}

/// The new versions found, by package.
pub fn found() -> rusqlite::Result<HashMap<String, Update>> {
    db::with(|db| {
        db.prepare_cached(
            "SELECT u.package, u.version_name, u.url, a.version_name FROM app_updates u
             JOIN apps a ON a.package = u.package WHERE u.version_name IS NOT NULL AND u.url IS NOT NULL",
        )?
        .query_map([], |row| {
            let update = Update {
                version_name: row.get(1)?,
                url: row.get(2)?,
            };
            Ok((row.get(0)?, update, row.get::<_, String>(3)?))
        })?
        .filter_map(|row| match row {
            Ok((package, update, installed)) => {
                is_newer(&update.version_name, &installed).then_some(Ok((package, update)))
            }
            Err(e) => Some(Err(e)),
        })
        .collect()
    })
}

fn numbers(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter_map(|part| part.parse().ok())
        .collect()
}

/// By their numbers (1.10 is newer than 1.9).
fn is_newer(version: &str, installed: &str) -> bool {
    let (mut new, mut old) = (numbers(version), numbers(installed));
    let length = new.len().max(old.len());
    new.resize(length, 0);
    old.resize(length, 0);
    new > old
}

fn tag<'a>(item: &'a str, name: &str) -> Option<&'a str> {
    let (_, rest) = item.split_once(&format!("<{name}>"))?;
    Some(rest.split_once(&format!("</{name}>"))?.0.trim())
}

/// The newest version of a feed that isn't a test one: «Name 1.2.3 by Developer».
fn newest(feed: &str) -> Option<Update> {
    feed.split("<item>")
        .skip(1)
        .filter_map(|item| {
            let title = tag(item, "title")?;
            let title = title.rsplit_once(" by ").map_or(title, |(name, _)| name);
            let lower = title.to_ascii_lowercase();
            if lower.contains("alpha") || lower.contains("beta") {
                return None;
            }
            let version = title
                .split_whitespace()
                .rfind(|word| word.starts_with(|c: char| c.is_ascii_digit()))?;
            let url = tag(item, "link").filter(|url| page(url).is_some())?;
            Some(Update {
                version_name: version.to_string(),
                url: url.to_string(),
            })
        })
        .reduce(|best, next| {
            if is_newer(&next.version_name, &best.version_name) {
                next
            } else {
                best
            }
        })
}

async fn check_app(package: &str, page: &str) -> anyhow::Result<()> {
    let feed = http()
        .get(format!("{page}feed/"))
        .timeout(Duration::from_secs(30))
        .send()
        .await?
        .error_for_status()?
        .text()
        .await?;
    let Some(update) = newest(&feed) else {
        return Ok(());
    };
    db::with(|db| {
        db.execute(
            "UPDATE app_updates SET version_name = ?2, url = ?3 WHERE package = ?1",
            params![package, update.version_name, update.url],
        )
    })?;
    Ok(())
}

/// Looks for the new versions of all the apps that have a feed.
pub async fn check() -> anyhow::Result<()> {
    let apps: Vec<(String, String)> = db::with(|db| {
        db.prepare_cached("SELECT package, page FROM app_updates")?
            .query_map([], |row| Ok((row.get(0)?, row.get(1)?)))?
            .collect()
    })?;
    let mut failed = None;
    for (index, (package, page)) in apps.iter().enumerate() {
        if index > 0 {
            tokio::time::sleep(PAUSE).await;
        }
        if let Err(e) = check_app(package, page).await {
            tracing::warn!("[Library] {package}: {e:#}");
            failed = Some(e);
        }
    }
    failed.map_or(Ok(()), |e| {
        Err(e.context(tr!("droid.desktop.library.storeNotResponding")))
    })
}

/// Every 12 hours, if the user wants to.
pub async fn watch() {
    tokio::time::sleep(FIRST).await;
    loop {
        if settings::get(settings::CHECK_APPS).as_deref() == Some("true")
            && store::all().is_ok_and(|apps| !apps.is_empty())
        {
            let _ = check().await;
        }
        tokio::time::sleep(EVERY).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_of_an_app() {
        let app = "https://www.apkmirror.com/apk/nintendo-co-ltd/nintendo-switch-online/";
        for address in [
            app.to_string(),
            format!("{app}nintendo-switch-app-3-7-0-release/x-download/download/?key=1"),
        ] {
            assert_eq!(page(&address).as_deref(), Some(app));
        }
        for address in [
            "https://www.apkmirror.com/?s=zelda",
            "https://www.apkmirror.com/apk/nintendo-co-ltd/",
            "https://example.org/apk/a/b/",
        ] {
            assert_eq!(page(address), None, "{address}");
        }
    }

    #[test]
    fn the_newest_version_of_a_feed() {
        let item = |title: &str, slug: &str| {
            format!(
                "<item><title>{title}</title><link>https://www.apkmirror.com/apk/a/b/{slug}/</link></item>"
            )
        };
        let feed = format!(
            "<title>Download 9 APKs</title>{}{}{}",
            item("Example 2 3.10.0-beta01 by Someone 4", "c"),
            item("Example 2 3.7.0 by Someone 4", "d"),
            item("Example 2 3.6.9 by Someone 4", "e")
        );
        let newest = newest(&feed).unwrap();
        assert_eq!(newest.version_name, "3.7.0");
        assert_eq!(newest.url, "https://www.apkmirror.com/apk/a/b/d/");
    }

    #[test]
    fn versions_are_compared_by_their_numbers() {
        assert!(is_newer("1.10", "1.9"));
        assert!(is_newer("2.0.1", "2.0"));
        assert!(!is_newer("2.0", "2.0.0"));
        assert!(!is_newer("1.9", "1.10"));
    }
}
