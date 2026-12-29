//! A new Android in place of the one in use, when a version of Wavyn brings another (`ANDROID`), keeping the apps and their
//! data.
//!
//! The data is in its own disk, encrypted with keys that are in the one of the system (its partition `metadata`): they go
//! to the new one. Until the new Android starts with all the apps, everything of the old one stays: the system in
//! `system.old`, what changed over it in `*.old`, and the data in a snapshot inside its own disk. If anything fails, the
//! old one comes back as it was.

use anyhow::Context;

use super::adb::Adb;
use super::download::ANDROID;
use super::machine::{DISKS, VARIABLES, directory, image};
use super::prepare::{self, move_to, read, write};
use crate::i18n::tr;
use crate::server::db;
use crate::server::settings;

const SNAPSHOT: &str = "before-update";
const SECTOR: u64 = 512;
/// Where the list of partitions is.
const TABLE: u64 = 1 << 20;
/// What is kept of the disk of the system.
const REPLACED: [&str; 2] = [DISKS[0], VARIABLES];

fn exists(path: &str) -> bool {
    directory().join(path).exists()
}

async fn rename(from: &str, to: &str) -> anyhow::Result<()> {
    move_to(&directory().join(from), &directory().join(to)).await
}

async fn snapshot(action: &str) -> anyhow::Result<()> {
    let data = format!("device/{}", DISKS[1]);
    image(&["snapshot", action, SNAPSHOT, &data]).await
}

/// Whether there is a new Android to install over the one in use.
pub fn outdated() -> bool {
    !pending()
        && !prepare::has_new_system()
        && settings::get(settings::REJECTED_ANDROID).as_deref() != Some(ANDROID.sha256)
}

/// Doesn't try this Android again in this computer.
pub fn reject() {
    settings::set_logged(settings::REJECTED_ANDROID, ANDROID.sha256);
}

/// Whether the new Android is in its place, but hasn't started yet.
pub fn pending() -> bool {
    exists("system.old")
}

/// Puts the new Android, already prepared in `system.new`, in the place of the one in use.
pub async fn apply() -> anyhow::Result<()> {
    let (old, new) = (format!("device/{}", DISKS[0]), "device/vda.new");
    let (at, size) = partition(&old, "metadata").await?;
    let keys = read(&old, at, size).await?;
    let (at, size) = partition(&format!("system.new/{}", DISKS[0]), "metadata").await?;
    anyhow::ensure!(keys.len() as u64 <= size, "metadata: {size}");

    // The data is over this disk, empty: it has to be the same one
    let (from, to) = (directory().join("system"), directory().join("system.new"));
    tokio::fs::copy(from.join(DISKS[1]), to.join(DISKS[1])).await?;
    // Of another try
    let _ = snapshot("-d").await;
    snapshot("-c").await?;

    rename("system", "system.old").await?;
    rename("system.new", "system").await?;
    for name in REPLACED {
        rename(&format!("device/{name}"), &format!("device/{name}.old")).await?;
    }
    let variables = directory().join("device").join(VARIABLES);
    tokio::fs::copy(directory().join("system").join(VARIABLES), variables).await?;
    let base = format!("../system/{}", DISKS[0]);
    image(&[
        "create", "-q", "-f", "qcow2", "-F", "qcow2", "-b", &base, new,
    ])
    .await?;
    write(new, at, keys).await?;
    // The last thing: with it, everything is in its place
    rename(new, &old).await
}

/// What was left halfway if Wavyn closed. Before starting Android.
pub async fn recover() -> anyhow::Result<()> {
    if pending() {
        let whole = prepare::has_new_system()
            && REPLACED.iter().all(|name| {
                exists(&format!("device/{name}")) && exists(&format!("device/{name}.old"))
            });
        return if whole { Ok(()) } else { undo().await };
    }
    let folder = directory().join("system.trash");
    if folder.exists() {
        tokio::fs::remove_dir_all(folder).await?;
    }
    // Android was on when the update ended: its disk couldn't change
    let left = directory().join(format!("device/{}.old", DISKS[0]));
    if left.exists() {
        let _ = snapshot("-d").await;
        let _ = tokio::fs::remove_file(directory().join(format!("device/{VARIABLES}.old"))).await;
        tokio::fs::remove_file(left).await?;
    }
    Ok(())
}

/// The new Android works: the old one isn't needed.
pub async fn finish() -> anyhow::Result<()> {
    rename("system.old", "system.trash").await?;
    tokio::fs::remove_dir_all(directory().join("system.trash")).await?;
    Ok(())
}

/// Back to the old Android. `system.old` moves the last: until then, it can be repeated.
pub async fn undo() -> anyhow::Result<()> {
    if !pending() {
        return Ok(());
    }
    for name in REPLACED {
        let (now, old) = (format!("device/{name}"), format!("device/{name}.old"));
        if exists(&old) {
            rename(&old, &now).await?;
        }
    }
    let _ = tokio::fs::remove_file(directory().join("device/vda.new")).await;
    if exists(&format!("system/{}", DISKS[1])) {
        snapshot("-a").await?;
    }
    let system = directory().join("system");
    if system.exists() {
        tokio::fs::remove_dir_all(&system).await?;
    }
    rename("system.old", "system").await?;
    let _ = snapshot("-d").await;
    Ok(())
}

/// Whether the new Android has all the apps of the old one.
pub async fn check(adb: &Adb) -> anyhow::Result<()> {
    let apps: Vec<String> = db::with(|db| {
        db.prepare("SELECT package FROM android_apps")?
            .query_map([], |row| row.get(0))?
            .collect()
    })?;
    let installed = adb.shell("pm list packages").await?;
    for app in apps {
        anyhow::ensure!(
            installed
                .lines()
                .any(|line| line.trim() == format!("package:{app}")),
            "{}",
            tr!("droid.desktop.android.missingApp", name = app)
        );
    }
    Ok(())
}

// ── The partitions of a disk ─────────────────────────────────────────────────────────────────────────────────────────

/// Where a partition is, and its size, in bytes.
async fn partition(disk: &str, name: &str) -> anyhow::Result<(u64, u64)> {
    find(&read(disk, 0, TABLE).await?, name).with_context(|| format!("{disk}: {name}"))
}

/// In a GPT table.
fn find(table: &[u8], name: &str) -> Option<(u64, u64)> {
    let header = table.get(512..1024)?;
    if !header.starts_with(b"EFI PART") {
        return None;
    }
    let long =
        |bytes: &[u8], at: usize| Some(u64::from_le_bytes(bytes.get(at..at + 8)?.try_into().ok()?));
    let short = |at: usize| Some(u32::from_le_bytes(header.get(at..at + 4)?.try_into().ok()?));
    let start = usize::try_from(long(header, 72)?.checked_mul(SECTOR)?).ok()?;
    let (count, size) = (short(80)? as usize, short(84)? as usize);
    if size < 128 {
        return None;
    }
    let entry = table
        .get(start..)?
        .chunks_exact(size)
        .take(count)
        .find(|entry| {
            let (letters, _) = entry[56..128].as_chunks::<2>();
            letters
                .iter()
                .map(|pair| u16::from_le_bytes(*pair))
                .take_while(|letter| *letter != 0)
                .eq(name.encode_utf16())
        })?;
    let (first, last) = (long(entry, 32)?, long(entry, 40)?);
    let length = last.checked_sub(first)?.checked_add(1)?;
    Some((first.checked_mul(SECTOR)?, length.checked_mul(SECTOR)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn partitions() {
        let mut table = vec![0; 4096];
        table[512..520].copy_from_slice(b"EFI PART");
        table[512 + 72] = 2;
        table[512 + 80] = 4;
        table[512 + 84] = 128;
        for (index, (name, first, last)) in [("misc", 40_u64, 47_u64), ("metadata", 48, 111)]
            .iter()
            .enumerate()
        {
            let entry = &mut table[1024 + index * 128..][..128];
            entry[32..40].copy_from_slice(&first.to_le_bytes());
            entry[40..48].copy_from_slice(&last.to_le_bytes());
            for (at, letter) in name.encode_utf16().enumerate() {
                entry[56 + at * 2..][..2].copy_from_slice(&letter.to_le_bytes());
            }
        }
        assert_eq!(find(&table, "metadata"), Some((48 * 512, 64 * 512)));
        assert_eq!(find(&table, "meta"), None);
        assert_eq!(find(&vec![0; 4096], "metadata"), None);
    }
}
