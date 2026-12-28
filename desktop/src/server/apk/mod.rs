//! Reading the files of the Android apps, without the tools of Android: an APK alone or in several parts (APKS, XAPK,
//! APKM). Nothing of them is ever changed.

mod chunks;
mod signature;
mod table;
mod xml;

use std::collections::BTreeSet;
use std::fs::File;
use std::io::{BufReader, Read};
use std::path::{Path, PathBuf};

use anyhow::Context;
use zip::ZipArchive;

use chunks::Value;
use table::Table;
use xml::{Element, attr};

type Zip = ZipArchive<BufReader<File>>;

const MANIFEST: &str = "AndroidManifest.xml";
const MAX_MANIFEST: u64 = 16 * 1024 * 1024;
const MAX_TABLE: u64 = 256 * 1024 * 1024;
const MAX_ICON: u64 = 8 * 1024 * 1024;

/// What it seems to use of Google. Only a hint: finding it doesn't mean the app can't work without it.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Google {
    pub services: bool,
    /// Purchases or licenses of the Play Store.
    pub store: bool,
}

#[derive(Debug)]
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
    /// The SHA-256 of its certificate.
    pub certificate: String,
    pub google: Google,
    /// PNG, WebP or JPEG.
    pub icon: Option<Vec<u8>>,
}

/// One of the files of an app.
struct Part {
    zip: Zip,
    package: String,
    version_code: i64,
    /// Its name if it isn't the main one.
    split: Option<String>,
    certificate: String,
    elements: Vec<Element>,
}

pub fn open_zip(path: &Path) -> anyhow::Result<Zip> {
    ZipArchive::new(BufReader::new(File::open(path)?)).map_err(|e| {
        tracing::warn!("[APK] {e}");
        anyhow::anyhow!("El archivo no es un APK o está dañado.")
    })
}

/// Whether it is an APK, not a file with several inside.
pub fn is_apk(zip: &Zip) -> bool {
    zip.index_for_name(MANIFEST).is_some()
}

/// A file of the zip, if it is there and isn't bigger than that (the size it says can be false).
fn read_entry(zip: &mut Zip, name: &str, limit: u64) -> Option<Vec<u8>> {
    let entry = zip.by_name(name).ok()?;
    let mut data = Vec::new();
    entry.take(limit + 1).read_to_end(&mut data).ok()?;
    (data.len() as u64 <= limit).then_some(data)
}

fn number(value: Option<&Value>) -> Option<u32> {
    match value? {
        Value::Number(number) => Some(*number),
        Value::Text(text) => text.parse().ok(),
        Value::Reference(_) => None,
    }
}

fn text(value: Option<&Value>) -> Option<&str> {
    match value? {
        Value::Text(text) => Some(text),
        _ => None,
    }
}

/// The names Android accepts for a package. It is also the name of its folder.
pub fn is_package_name(name: &str) -> bool {
    name.len() <= 200
        && name.contains('.')
        && name.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic())
                && part.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
        })
}

impl Part {
    fn open(path: &Path) -> anyhow::Result<Self> {
        let mut zip = open_zip(path)?;
        let elements = read_entry(&mut zip, MANIFEST, MAX_MANIFEST)
            .and_then(|data| xml::elements(&data))
            .context("No se puede leer el manifiesto del APK: está dañado o no es una aplicación de Android.")?;
        let manifest = elements
            .iter()
            .find(|e| e.name == "manifest")
            .context("El APK no tiene un manifiesto válido.")?;
        let package = manifest
            .plain("package")
            .filter(|name| is_package_name(name))
            .context("El APK no tiene un nombre de paquete válido.")?
            .to_string();
        let major = number(manifest.get(attr::VERSION_CODE_MAJOR)).unwrap_or(0);
        let minor = number(manifest.get(attr::VERSION_CODE)).unwrap_or(0);
        let split = manifest
            .plain("split")
            .filter(|s| !s.is_empty())
            .map(String::from);
        let certificate = certificate(path, &mut zip)
            .context("El APK no está firmado: Android no permite instalarlo.")?;
        Ok(Self {
            package,
            version_code: (i64::from(major) << 32) | i64::from(minor),
            split,
            certificate: signature::fingerprint(&certificate),
            elements,
            zip,
        })
    }
}

fn certificate(path: &Path, zip: &mut Zip) -> Option<Vec<u8>> {
    if let Some(found) =
        signature::from_block(&mut File::open(path).ok()?, zip.central_directory_start())
    {
        return Some(found);
    }
    let name = zip
        .file_names()
        .flatten()
        .find(|name| {
            let name = name.to_ascii_uppercase();
            name.strip_prefix("META-INF/").is_some_and(|n| {
                !n.contains('/') && [".RSA", ".DSA", ".EC"].iter().any(|e| n.ends_with(e))
            })
        })?
        .to_string();
    signature::from_pkcs7(&read_entry(zip, &name, MAX_MANIFEST)?)
}

/// The resources of all the parts: the ones of each language and screen come in parts of their own.
struct Resources<'a> {
    tables: Vec<Table<'a>>,
}

impl Resources<'_> {
    /// The values of a resource, following the references to others.
    fn resolve(&self, id: u32) -> Vec<table::Entry> {
        let mut found = Vec::new();
        let mut pending = vec![id];
        let mut seen = BTreeSet::new();
        while let Some(id) = pending.pop() {
            if seen.len() > 32 || !seen.insert(id) {
                continue;
            }
            for entry in self.tables.iter().flat_map(|t| t.values(id)) {
                match entry.value {
                    Value::Reference(other) => pending.push(other),
                    _ => found.push(entry),
                }
            }
        }
        found
    }

    /// A text in Spanish, in the language of the app or in English, in this order.
    fn text(&self, value: &Value) -> Option<String> {
        let id = match value {
            Value::Text(text) => return Some(text.clone()),
            Value::Reference(id) => *id,
            Value::Number(_) => return None,
        };
        let rank = |language: &str| match language {
            "es" => 0,
            "" => 1,
            "en" => 2,
            _ => 3,
        };
        self.resolve(id)
            .into_iter()
            .filter_map(|entry| match entry.value {
                Value::Text(text) => Some((rank(&entry.language), text)),
                _ => None,
            })
            .min_by_key(|(rank, _)| *rank)
            .map(|(_, text)| text)
    }

    /// The files of a picture, the biggest first.
    fn files(&self, id: u32) -> Vec<String> {
        let mut files: Vec<(u16, String)> = self
            .resolve(id)
            .into_iter()
            .filter_map(|entry| match entry.value {
                Value::Text(path) => Some((entry.density, path)),
                _ => None,
            })
            .collect();
        files.sort_by_key(|(density, _)| std::cmp::Reverse(*density));
        files.into_iter().map(|(_, path)| path).collect()
    }
}

pub fn is_picture(data: &[u8]) -> bool {
    data.starts_with(b"\x89PNG")
        || data.starts_with(b"\xff\xd8\xff")
        || (data.starts_with(b"RIFF") && data.get(8..12) == Some(b"WEBP"))
}

/// The picture of an icon. The ones made only of vectors have none: the page shows a generic one.
fn picture(resources: &Resources, zips: &mut [Zip], id: u32, depth: u8) -> Option<Vec<u8>> {
    let mut drawings = Vec::new();
    for path in resources.files(id) {
        let data = zips
            .iter_mut()
            .find_map(|zip| read_entry(zip, &path, MAX_ICON));
        match data {
            Some(data) if is_picture(&data) => return Some(data),
            Some(data) => drawings.push(data),
            None => {}
        }
    }
    if depth == 0 {
        return None;
    }
    // An adaptive icon: the picture in front
    drawings
        .iter()
        .filter_map(|data| xml::elements(data))
        .flatten()
        .filter(|e| e.name == "foreground" || e.name == "bitmap")
        .find_map(|e| match e.get(attr::DRAWABLE)? {
            Value::Reference(id) => picture(resources, zips, *id, depth - 1),
            _ => None,
        })
}

fn google(elements: &[Element], permissions: &[String]) -> Google {
    let store = permissions
        .iter()
        .any(|p| p == "com.android.vending.BILLING" || p == "com.android.vending.CHECK_LICENSE");
    let services = store
        || permissions
            .iter()
            .any(|p| p.starts_with("com.google.android.c2dm."))
        || elements
            .iter()
            .filter(|e| ["meta-data", "service", "receiver", "provider"].contains(&&*e.name))
            .filter_map(|e| text(e.get(attr::NAME)))
            .any(|name| {
                [
                    "com.google.android.gms",
                    "com.google.firebase",
                    "com.google.android.geo",
                ]
                .iter()
                .any(|prefix| name.starts_with(prefix))
            });
    Google { services, store }
}

/// Reads an app from its files. It also answers which one is the main one.
pub fn read(paths: &[PathBuf]) -> anyhow::Result<(App, usize)> {
    let mut parts = paths
        .iter()
        .map(|path| Part::open(path))
        .collect::<anyhow::Result<Vec<_>>>()?;
    let mains: Vec<usize> = (0..parts.len())
        .filter(|i| parts[*i].split.is_none())
        .collect();
    let [main] = mains[..] else {
        anyhow::bail!("El archivo no tiene una única aplicación.");
    };
    for part in &parts {
        anyhow::ensure!(
            part.package == parts[main].package
                && part.version_code == parts[main].version_code
                && part.certificate == parts[main].certificate,
            "Las partes del archivo no son de la misma aplicación y versión."
        );
    }

    let architectures: BTreeSet<String> = parts
        .iter()
        .flat_map(|p| p.zip.file_names().flatten())
        .filter_map(|name| {
            let (folder, file) = name.strip_prefix("lib/")?.split_once('/')?;
            file.ends_with(".so").then(|| folder.to_string())
        })
        .collect();
    let tables: Vec<Vec<u8>> = parts
        .iter_mut()
        .filter_map(|p| read_entry(&mut p.zip, "resources.arsc", MAX_TABLE))
        .collect();
    let resources = Resources {
        tables: tables.iter().filter_map(|data| Table::new(data)).collect(),
    };

    let base = parts.swap_remove(main);
    let find = |name: &str| base.elements.iter().find(|e| e.name == name);
    let manifest = find("manifest").context("El APK no tiene un manifiesto válido.")?;
    let application = find("application");
    let sdk = find("uses-sdk");
    let mut permissions: Vec<String> = base
        .elements
        .iter()
        .filter(|e| e.name.starts_with("uses-permission"))
        .filter_map(|e| text(e.get(attr::NAME)).map(String::from))
        .collect();
    permissions.sort_unstable();
    permissions.dedup();
    let name = application
        .and_then(|a| a.get(attr::LABEL))
        .and_then(|label| resources.text(label))
        .map(|name| name.trim().to_string())
        .filter(|name| !name.is_empty());
    let version_name = manifest
        .get(attr::VERSION_NAME)
        .and_then(|version| resources.text(version));
    let min_sdk = number(sdk.and_then(|s| s.get(attr::MIN_SDK))).unwrap_or(1);
    let mut app = App {
        name: name.unwrap_or_else(|| base.package.clone()),
        version_name: version_name.unwrap_or_else(|| base.version_code.to_string()),
        version_code: base.version_code,
        min_sdk,
        target_sdk: number(sdk.and_then(|s| s.get(attr::TARGET_SDK))).unwrap_or(min_sdk),
        architectures: architectures.into_iter().collect(),
        google: google(&base.elements, &permissions),
        permissions,
        certificate: base.certificate.clone(),
        package: base.package.clone(),
        icon: None,
    };
    let icon = application.and_then(|a| a.get(attr::ICON)).cloned();
    if let Some(Value::Reference(id)) = icon {
        let mut zips: Vec<Zip> = parts.into_iter().map(|p| p.zip).collect();
        zips.push(base.zip);
        app.icon = picture(&resources, &mut zips, id, 3);
    }
    Ok((app, main))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_names_of_the_packages() {
        for name in ["com.example.app", "org.a_b.C9"] {
            assert!(is_package_name(name), "{name}");
        }
        for name in [
            "app",
            "com..app",
            "..",
            "com.a/../b",
            r"com.a\b",
            "com.1a",
            "",
        ] {
            assert!(!is_package_name(name), "{name}");
        }
    }

    /// Wrong bytes never stop the app: each byte of a small document changed, and cut at every length.
    #[test]
    fn broken_files_are_rejected() {
        let mut pool = vec![
            1, 0, 28, 0, 0, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0, 0, 0, 1, 0, 0, 32, 0, 0, 0,
        ];
        pool.extend([0; 4]);
        pool.extend([0; 4]);
        pool.extend([1, 1, b'a', 0]);
        pool[4] = pool.len() as u8;
        let mut element = vec![2, 1, 16, 0, 36, 0, 0, 0];
        element.extend([0; 8]);
        element.extend([0xff; 4]);
        element.extend([0; 4]);
        element.extend([20, 0, 20, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        let mut document = vec![3, 0, 8, 0, 0, 0, 0, 0];
        document.extend(&pool);
        document.extend(&element);
        document[4] = document.len() as u8;
        assert_eq!(xml::elements(&document).unwrap()[0].name, "a");

        for at in 0..document.len() {
            let _ = xml::elements(&document[..at]);
            for value in [0, 1, 0x7f, 0x80, 0xff] {
                let mut broken = document.clone();
                broken[at] = value;
                let _ = xml::elements(&broken);
                let _ = Table::new(&broken).map(|t| t.values(0x7f01_0000));
                let _ = signature::from_pkcs7(&broken);
            }
        }
    }

    /// Real apps: `WAVYN_TEST_APKS=<folder> cargo test real_apps -- --ignored --nocapture`.
    #[test]
    #[ignore = "necesita una carpeta con APK"]
    fn real_apps() {
        let folder = std::env::var("WAVYN_TEST_APKS").expect("WAVYN_TEST_APKS");
        for entry in std::fs::read_dir(folder).unwrap() {
            let path = entry.unwrap().path();
            match read(std::slice::from_ref(&path)) {
                Ok((app, _)) => println!(
                    "{:?}: {} «{}» {} ({}) sdk {}-{} {:?} {:?} {} permisos, icono {:?}, {}",
                    path.file_name().unwrap(),
                    app.package,
                    app.name,
                    app.version_name,
                    app.version_code,
                    app.min_sdk,
                    app.target_sdk,
                    app.architectures,
                    app.google,
                    app.permissions.len(),
                    app.icon.map(|i| i.len()),
                    app.certificate
                ),
                Err(e) => println!("{:?}: {e:#}", path.file_name().unwrap()),
            }
        }
    }
}
