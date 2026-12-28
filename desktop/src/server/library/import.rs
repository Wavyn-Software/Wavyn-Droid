//! Adding an app to the library from a file: an APK, or one with several inside (APKS, XAPK, APKM).

use std::fs::{self, File};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use anyhow::Context;
use serde::Serialize;
use sha2::{Digest, Sha256};

use super::store::{self, App};
use crate::server::apk;
use crate::server::{android, db};

const MAX_PARTS: usize = 300;
/// Of everything inside a file.
const MAX_SIZE: u64 = 16 * 1024 * 1024 * 1024;
pub const ICON: &str = "icon";

/// One at a time: two of the same app would step on each other.
static IMPORT: Mutex<()> = Mutex::new(());

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum Outcome {
    Imported,
    Updated,
    /// The library already has that same file.
    Already,
}

/// A folder of its own for a file that is being received. It is removed when it is no longer used.
pub struct Incoming(PathBuf);

impl Incoming {
    pub fn new() -> anyhow::Result<Self> {
        let folder = super::incoming().join(uuid::Uuid::new_v4().to_string());
        fs::create_dir_all(&folder)?;
        Ok(Self(folder))
    }

    /// Where the file received goes.
    pub fn file(&self) -> PathBuf {
        self.0.join("received")
    }
}

impl Drop for Incoming {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Whether a version can take the place of the one there is.
fn check_update(current: &App, new: &apk::App) -> anyhow::Result<()> {
    anyhow::ensure!(
        current.certificate == new.certificate,
        "«{}» ya está en la biblioteca con la firma de otro desarrollador. Para usar esta, borra antes la que tienes.",
        current.name
    );
    anyhow::ensure!(
        new.version_code >= current.version_code,
        "Ya tienes una versión más nueva de «{}» ({}). Para volver a la {}, borra antes la que tienes.",
        current.name,
        current.version_name,
        new.version_name
    );
    Ok(())
}

fn sha256(path: &Path) -> anyhow::Result<String> {
    let mut hash = Sha256::new();
    std::io::copy(&mut File::open(path)?, &mut hash)?;
    Ok(android::catalog::hex(&hash.finalize()))
}

/// The name of the extra data of an app (main.12.org.example.app.obb): what comes in the file isn't used as a path.
fn is_obb(name: &str, package: &str) -> bool {
    let Some((kind, rest)) = name.split_once('.') else {
        return false;
    };
    let Some((version, rest)) = rest.split_once('.') else {
        return false;
    };
    ["main", "patch"].contains(&kind)
        && !version.is_empty()
        && version.bytes().all(|b| b.is_ascii_digit())
        && rest.strip_suffix(".obb") == Some(package)
}

/// Takes the APKs out of a file, and the names of its extra data.
fn extract(received: &Path, to: &Path) -> anyhow::Result<(Vec<PathBuf>, Vec<String>)> {
    let mut zip = apk::open_zip(received)?;
    let names: Vec<String> = zip
        .file_names()
        .flatten()
        .map(|name| name.into_owned())
        .collect();
    let mut left = MAX_SIZE.min(
        android::free_disk(to)
            .unwrap_or(u64::MAX)
            .saturating_sub(1024 * 1024 * 1024),
    );
    let mut parts = Vec::new();
    // bundletool also puts there the whole app again, for the old versions of Android
    for name in names
        .iter()
        .filter(|n| n.to_ascii_lowercase().ends_with(".apk") && !n.starts_with("standalones/"))
    {
        anyhow::ensure!(
            parts.len() < MAX_PARTS,
            "El archivo tiene demasiadas partes."
        );
        let path = to.join(format!("part-{}.apk", parts.len()));
        copy_entry(&mut zip, name, &path, &mut left)?;
        parts.push(path);
    }
    anyhow::ensure!(
        !parts.is_empty(),
        "El archivo no tiene ninguna aplicación de Android."
    );
    let extra = names
        .into_iter()
        .filter(|n| n.to_ascii_lowercase().ends_with(".obb"))
        .collect();
    Ok((parts, extra))
}

fn copy_entry<R: Read + std::io::Seek>(
    zip: &mut zip::ZipArchive<R>,
    name: &str,
    to: &Path,
    left: &mut u64,
) -> anyhow::Result<()> {
    let entry = zip.by_name(name).context("El archivo está dañado.")?;
    let mut file = File::create(to)?;
    let copied = std::io::copy(&mut entry.take(*left + 1), &mut file)
        .context("No se puede extraer el archivo: está dañado o falta espacio.")?;
    anyhow::ensure!(copied <= *left, "No hay espacio para extraer el archivo.");
    *left -= copied;
    file.flush()?;
    Ok(())
}

/// Adds the file received to the library (it takes a while: outside the async threads). `expected`: what it must be, if
/// it comes from a catalog.
pub fn import(
    incoming: &Incoming,
    source: &str,
    expected: Option<(&str, i64)>,
) -> anyhow::Result<(App, Outcome)> {
    let _one = IMPORT.lock().unwrap_or_else(|e| e.into_inner());
    let received = incoming.file();
    let hash = sha256(&received)?;
    let stage = incoming.0.join("app");
    fs::create_dir_all(&stage)?;

    let single = apk::is_apk(&apk::open_zip(&received)?);
    let (parts, extra) = if single {
        (vec![received.clone()], Vec::new())
    } else {
        extract(&received, &stage)?
    };
    let (new, main) = apk::read(&parts)?;
    if let Some((package, version)) = expected {
        anyhow::ensure!(
            new.package == package && new.version_code == version,
            "La descarga no es la aplicación que dice el catálogo."
        );
    }
    let current = store::find(&new.package)?;
    if let Some(current) = current {
        check_update(&current, &new)?;
        if current.sha256 == hash && current.path().is_dir() {
            return Ok((current, Outcome::Already));
        }
    }

    // The files, with names of this app
    let mut files = vec!["base.apk".to_string()];
    for (index, part) in parts.iter().enumerate() {
        if index == main {
            fs::rename(part, stage.join(&files[0]))?;
        } else {
            let name = format!("split-{index}.apk");
            fs::rename(part, stage.join(&name))?;
            files.push(name);
        }
    }
    let mut left = MAX_SIZE;
    for entry in extra {
        let name = entry.rsplit(['/', '\\']).next().unwrap_or_default();
        if is_obb(name, &new.package) && !files.iter().any(|f| f == name) {
            copy_entry(
                &mut apk::open_zip(&received)?,
                &entry,
                &stage.join(name),
                &mut left,
            )?;
            files.push(name.to_string());
        }
    }
    let size = files
        .iter()
        .map(|name| fs::metadata(stage.join(name)).map(|m| m.len()))
        .sum::<std::io::Result<u64>>()?;
    if let Some(icon) = &new.icon {
        fs::write(stage.join(ICON), icon)?;
    }

    // To its folder, and only then to the database: if something fails, the version there was is still whole
    let folder = format!("{}-{}", new.version_code, &hash[..12]);
    let home = super::directory().join(&new.package);
    let target = home.join(&folder);
    fs::create_dir_all(&home)?;
    let _ = fs::remove_dir_all(&target);
    fs::rename(&stage, &target).context("No se puede guardar la aplicación.")?;
    let now = db::now_ms();
    let app = App {
        recommended: store::recommended(&new),
        package: new.package,
        name: new.name,
        version_name: new.version_name,
        version_code: new.version_code,
        min_sdk: new.min_sdk,
        target_sdk: new.target_sdk,
        architectures: new.architectures,
        permissions: new.permissions,
        certificate: new.certificate,
        sha256: hash,
        size,
        folder,
        files,
        icon: new.icon.is_some(),
        kind: None,
        source: source.to_string(),
        auto_update: true,
        imported_at: now,
        updated_at: now,
    };
    let outcome = if store::find(&app.package)?.is_some() {
        Outcome::Updated
    } else {
        Outcome::Imported
    };
    if let Err(e) = store::save(&app) {
        let _ = fs::remove_dir_all(&target);
        return Err(e.into());
    }
    remove_others(&home, &app.folder);
    tracing::info!(
        "[Library] {} {} ({}): {outcome:?}",
        app.package,
        app.version_name,
        app.version_code
    );
    Ok((store::get(&app.package)?, outcome))
}

/// The versions before the one there is.
fn remove_others(home: &Path, keep: &str) {
    for entry in fs::read_dir(home).into_iter().flatten().flatten() {
        if entry.file_name() != keep {
            let _ = fs::remove_dir_all(entry.path());
        }
    }
}

pub fn remove(package: &str) -> anyhow::Result<()> {
    let _one = IMPORT.lock().unwrap_or_else(|e| e.into_inner());
    let app = store::get(package)?;
    store::delete(&app.package)?;
    if let Err(e) = fs::remove_dir_all(super::directory().join(&app.package)) {
        tracing::warn!("[Library] No se pueden borrar los archivos de {package}: {e}");
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn version(code: i64, certificate: &str) -> apk::App {
        apk::App {
            package: "org.example.app".into(),
            name: "Ejemplo".into(),
            version_name: "1".into(),
            version_code: code,
            min_sdk: 24,
            target_sdk: 35,
            architectures: vec!["arm64-v8a".into()],
            permissions: Vec::new(),
            certificate: certificate.into(),
            google: apk::Google::default(),
            icon: None,
        }
    }

    #[test]
    fn only_newer_versions_of_the_same_developer() {
        let current = store::tests::app(5);
        assert!(check_update(&current, &version(6, "aa")).is_ok());
        assert!(check_update(&current, &version(5, "aa")).is_ok());
        assert!(check_update(&current, &version(4, "aa")).is_err());
        assert!(check_update(&current, &version(6, "bb")).is_err());
    }

    #[test]
    fn arm_apps_need_the_translation() {
        use android::catalog::ImageKind;
        assert_eq!(store::recommended(&version(1, "aa")), ImageKind::GoogleApis);
    }

    #[test]
    fn the_names_of_the_extra_data() {
        let package = "org.example.app";
        assert!(is_obb("main.12.org.example.app.obb", package));
        for name in [
            "main.12.org.other.obb",
            "main..org.example.app.obb",
            "other.1.org.example.app.obb",
            "org.example.app.obb",
        ] {
            assert!(!is_obb(name, package), "{name}");
        }
    }
}
