//! APKMirror, the store that opens in the window (src/shared/Store.ts). The user browses and downloads there, as in a
//! browser: the app takes to the library the apps that are downloaded, and adds a button that chooses the variant
//! (apkmirror.js).

/// Where an app came from, in the library.
pub const APKMIRROR: &str = "apkmirror";
const DOMAIN: &str = "apkmirror.com";
const EXTENSIONS: &[&str] = &["apk", "apks", "xapk", "apkm"];

/// Whether an address is of the store.
pub fn contains(url: &str) -> bool {
    reqwest::Url::parse(url).is_ok_and(|url| {
        url.host_str()
            .and_then(|host| host.strip_suffix(DOMAIN))
            .is_some_and(|rest| rest.is_empty() || rest.ends_with('.'))
    })
}

/// Whether a file is one that the library can read.
pub fn is_app(name: &str) -> bool {
    name.rsplit_once('.')
        .is_some_and(|(_, extension)| EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_addresses_of_the_store() {
        assert!(contains("https://www.apkmirror.com/?s=a"));
        assert!(contains("https://apkmirror.com/"));
        for url in [
            "https://notapkmirror.com/",
            "https://apkmirror.com.example.org/",
            "https://example.org/?u=apkmirror.com",
            "blob:https://apkmirror.com/1",
        ] {
            assert!(!contains(url), "{url}");
        }
    }

    #[test]
    fn only_the_files_of_apps() {
        assert!(is_app("Example_1.0.XAPK"));
        assert!(!is_app("setup.exe"));
        assert!(!is_app("apk"));
    }
}
