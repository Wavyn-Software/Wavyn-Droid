//! The official repository of the Android SDK (the XML files sdkmanager reads): the emulator, adb and the system images,
//! in their stable versions, with their size, checksum and license.

use std::collections::HashMap;
use std::sync::Arc;
use std::time::{Duration, Instant};

use anyhow::Context;
use serde::{Deserialize, Serialize};
use sha1::{Digest, Sha1};

use crate::server::http;

pub const REPOSITORY: &str = "https://dl.google.com/android/repository/";
const STABLE: &str = "channel-0";
const CACHE: Duration = Duration::from_secs(60 * 60);
/// Older ones lack the translation of the ARM apps or are no longer updated.
const MIN_API: u32 = 30;
pub const EMULATOR: &str = "emulator";
pub const PLATFORM_TOOLS: &str = "platform-tools";

/// What Android has of Google.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Deserialize, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageKind {
    /// AOSP: nothing of Google.
    Standard,
    GoogleApis,
    /// Google Play Services and the Play Store.
    GooglePlay,
}

impl ImageKind {
    /// Its name in the database and in the API.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Standard => "standard",
            Self::GoogleApis => "google_apis",
            Self::GooglePlay => "google_play",
        }
    }

    pub fn parse(text: &str) -> Option<Self> {
        [Self::Standard, Self::GoogleApis, Self::GooglePlay]
            .into_iter()
            .find(|kind| kind.as_str() == text)
    }

    fn of_tag(tag: &str) -> Option<Self> {
        match tag {
            "default" => Some(Self::Standard),
            "google_apis" => Some(Self::GoogleApis),
            "google_apis_playstore" => Some(Self::GooglePlay),
            _ => None,
        }
    }
}

/// The parts of the path of a system image: system-images;android-34;google_apis;x86_64.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ImagePath {
    pub api: u32,
    pub tag: String,
    pub kind: ImageKind,
}

/// None if it isn't an image this app uses. It is also what makes a path that comes from the page safe to use as a folder.
pub fn parse_image(path: &str) -> Option<ImagePath> {
    let mut parts = path.split(';');
    let (root, android, tag, abi) = (parts.next()?, parts.next()?, parts.next()?, parts.next()?);
    if root != "system-images" || abi != "x86_64" || parts.next().is_some() {
        return None;
    }
    let api = android.strip_prefix("android-")?;
    if !api.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    Some(ImagePath {
        api: api.parse().ok().filter(|api| *api >= MIN_API)?,
        tag: tag.to_string(),
        kind: ImageKind::of_tag(tag)?,
    })
}

#[derive(Clone, Debug)]
pub struct Package {
    pub path: String,
    pub revision: String,
    pub size: u64,
    pub sha1: String,
    pub url: String,
    pub license: String,
}

#[derive(Clone, Debug, Serialize)]
pub struct License {
    pub id: String,
    pub text: String,
    /// The SHA-1 of the text: accepting it is accepting this exact text.
    pub hash: String,
}

#[derive(Debug, Default)]
pub struct Catalog {
    pub packages: HashMap<String, Package>,
    pub licenses: HashMap<String, License>,
}

impl Catalog {
    pub fn package(&self, path: &str) -> anyhow::Result<&Package> {
        self.packages
            .get(path)
            .with_context(|| format!("El repositorio de Android no ofrece «{path}»."))
    }
}

fn revision_numbers(revision: &str) -> Vec<u32> {
    revision
        .split('.')
        .map(|n| n.parse().unwrap_or(0))
        .collect()
}

/// Adds the stable packages for Windows of one of the XML files. `base` is the folder its archives are relative to.
fn read_manifest(catalog: &mut Catalog, xml: &str, base: &str) -> anyhow::Result<()> {
    type Node<'a> = roxmltree::Node<'a, 'a>;
    fn child<'a>(node: Node<'a>, name: &str) -> Option<Node<'a>> {
        node.children().find(|n| n.tag_name().name() == name)
    }
    fn text<'a>(node: Node<'a>, name: &str) -> Option<&'a str> {
        child(node, name)?.text().map(str::trim)
    }

    let document = roxmltree::Document::parse(xml)?;
    for node in document.root_element().children() {
        match node.tag_name().name() {
            "license" => {
                if let (Some(id), Some(body)) = (node.attribute("id"), node.text()) {
                    let body = body.trim().to_string();
                    let license = License {
                        id: id.to_string(),
                        hash: hex(&Sha1::digest(body.as_bytes())),
                        text: body,
                    };
                    catalog.licenses.insert(id.to_string(), license);
                }
            }
            "remotePackage" => {
                let Some(path) = node.attribute("path") else {
                    continue;
                };
                if ![EMULATOR, PLATFORM_TOOLS].contains(&path) && parse_image(path).is_none() {
                    continue;
                }
                let reference = |name| child(node, name).and_then(|n| n.attribute("ref"));
                if reference("channelRef") != Some(STABLE) {
                    continue;
                }
                let Some(license) = reference("uses-license") else {
                    continue;
                };
                let revision = child(node, "revision")
                    .into_iter()
                    .flat_map(|r| r.children())
                    .filter(|n| n.is_element())
                    .filter_map(|n| n.text())
                    .collect::<Vec<_>>()
                    .join(".");
                let archive = child(node, "archives")
                    .into_iter()
                    .flat_map(|a| a.children())
                    .filter(|a| a.is_element())
                    .find(|a| {
                        text(*a, "host-os").is_none_or(|os| os == "windows")
                            && text(*a, "host-arch").is_none_or(|arch| arch == "x64")
                    })
                    .and_then(|a| child(a, "complete"));
                let Some(archive) = archive else {
                    continue;
                };
                let checksum = child(archive, "checksum")
                    .filter(|c| c.attribute("type").is_none_or(|t| t == "sha1"))
                    .and_then(|c| c.text());
                let (Some(size), Some(sha1), Some(url)) = (
                    text(archive, "size").and_then(|s| s.parse().ok()),
                    checksum,
                    text(archive, "url"),
                ) else {
                    continue;
                };
                let newer = catalog.packages.get(path).is_none_or(|known| {
                    revision_numbers(&revision) > revision_numbers(&known.revision)
                });
                if newer {
                    catalog.packages.insert(
                        path.to_string(),
                        Package {
                            path: path.to_string(),
                            revision,
                            size,
                            sha1: sha1.trim().to_lowercase(),
                            url: format!("{base}{url}"),
                            license: license.to_string(),
                        },
                    );
                }
            }
            _ => {}
        }
    }
    Ok(())
}

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

async fn fetch(url: &str) -> anyhow::Result<String> {
    let response = http()
        .get(url)
        .timeout(Duration::from_secs(60))
        .send()
        .await?;
    Ok(response.error_for_status()?.text().await?)
}

async fn download() -> anyhow::Result<Catalog> {
    let folder = |tag: &str| format!("{REPOSITORY}sys-img/{tag}/");
    let (aosp, google, play) = (
        folder("android"),
        folder("google_apis"),
        folder("google_apis_playstore"),
    );
    let file = |base: &str| format!("{base}sys-img2-3.xml");
    let (tools_url, aosp_url, google_url, play_url) = (
        format!("{REPOSITORY}repository2-3.xml"),
        file(&aosp),
        file(&google),
        file(&play),
    );
    let (tools, standard, apis, store) = tokio::try_join!(
        fetch(&tools_url),
        fetch(&aosp_url),
        fetch(&google_url),
        fetch(&play_url)
    )
    .context("No se pudo consultar el repositorio de Android")?;
    let mut catalog = Catalog::default();
    for (xml, base) in [
        (&tools, REPOSITORY),
        (&standard, &aosp),
        (&apis, &google),
        (&store, &play),
    ] {
        read_manifest(&mut catalog, xml, base)?;
    }
    Ok(catalog)
}

/// The catalog, asked again after an hour.
pub async fn get() -> anyhow::Result<Arc<Catalog>> {
    static CATALOG: tokio::sync::Mutex<Option<(Instant, Arc<Catalog>)>> =
        tokio::sync::Mutex::const_new(None);
    let mut cached = CATALOG.lock().await;
    if let Some((at, catalog)) = cached.as_ref()
        && at.elapsed() < CACHE
    {
        return Ok(catalog.clone());
    }
    let catalog = Arc::new(download().await?);
    *cached = Some((Instant::now(), catalog.clone()));
    Ok(catalog)
}

#[cfg(test)]
mod tests {
    use super::*;

    const XML: &str = r#"<s:repo xmlns:s="x">
        <license id="lic" type="text"> Terms </license>
        <remotePackage path="emulator"><revision><major>37</major><minor>3</minor><micro>10</micro></revision>
            <uses-license ref="lic"/><channelRef ref="channel-0"/><archives>
            <archive><complete><size>1</size><checksum type="sha1">aa</checksum><url>linux.zip</url></complete><host-os>linux</host-os></archive>
            <archive><complete><size>2</size><checksum type="sha1">BB</checksum><url>arm.zip</url></complete><host-os>windows</host-os><host-arch>aarch64</host-arch></archive>
            <archive><complete><size>3</size><checksum type="sha1">CC</checksum><url>win.zip</url></complete><host-os>windows</host-os><host-arch>x64</host-arch></archive>
        </archives></remotePackage>
        <remotePackage path="emulator"><revision><major>37</major><minor>3</minor><micro>9</micro></revision>
            <uses-license ref="lic"/><channelRef ref="channel-0"/><archives>
            <archive><complete><size>9</size><checksum type="sha1">dd</checksum><url>old.zip</url></complete></archive></archives></remotePackage>
        <remotePackage path="emulator"><revision><major>38</major></revision>
            <uses-license ref="lic"/><channelRef ref="channel-2"/><archives>
            <archive><complete><size>9</size><checksum type="sha1">ee</checksum><url>dev.zip</url></complete></archive></archives></remotePackage>
    </s:repo>"#;

    #[test]
    fn the_newest_stable_package_for_windows_is_chosen() {
        let mut catalog = Catalog::default();
        read_manifest(&mut catalog, XML, "https://x/").unwrap();
        let package = catalog.package(EMULATOR).unwrap();
        assert_eq!(package.url, "https://x/win.zip");
        assert_eq!(package.revision, "37.3.10");
        assert_eq!(package.sha1, "cc");
        assert_eq!(catalog.licenses["lic"].text, "Terms");
    }

    #[test]
    fn only_the_images_of_the_app_are_accepted() {
        let image = parse_image("system-images;android-34;google_apis;x86_64").unwrap();
        assert_eq!((image.api, image.kind), (34, ImageKind::GoogleApis));
        for path in [
            "system-images;android-29;default;x86_64",
            "system-images;android-34;google_apis;arm64-v8a",
            "system-images;android-34;android-tv;x86_64",
            "system-images;android-..;default;x86_64",
            "system-images;android-34;..\\..;x86_64",
            "system-images;android-34;default;x86_64;..",
            "emulator",
        ] {
            assert!(parse_image(path).is_none(), "{path}");
        }
    }

    /// The real repository: `cargo test -- --ignored`.
    #[tokio::test]
    #[ignore = "usa la red"]
    async fn the_real_repository_is_read() {
        let catalog = download().await.unwrap();
        for path in [
            EMULATOR,
            PLATFORM_TOOLS,
            "system-images;android-34;default;x86_64",
            "system-images;android-34;google_apis;x86_64",
            "system-images;android-34;google_apis_playstore;x86_64",
        ] {
            let package = catalog.package(path).unwrap();
            assert!(catalog.licenses.contains_key(&package.license), "{path}");
            assert_eq!(package.sha1.len(), 40);
            let head = http().head(&package.url).send().await.unwrap();
            assert!(head.status().is_success(), "{}", package.url);
        }
    }
}
