//! entry.jar: what the index is and its hash, signed by F-Droid (the signature v1 of a jar). With the signature checked, it
//! doesn't matter which server it comes from.

use std::io::{Cursor, Read};

use base64::Engine;
use base64::engine::general_purpose::STANDARD;
use sha2::{Digest, Sha256};
use windows::Win32::Security::Cryptography::{
    CERT_CONTEXT, CRYPT_VERIFY_MESSAGE_PARA, CertFreeCertificateContext,
    CryptVerifyDetachedMessageSignature, PKCS_7_ASN_ENCODING, X509_ASN_ENCODING,
};

use crate::server::android::catalog::hex;

/// The key of the repository, as F-Droid publishes it (https://f-droid.org/docs/Release_Channels_and_Signing_Keys/).
const FINGERPRINT: &str = "43238d512c1e5eb2d6569f4a3afbf5523418b82e0a3ed1552770abb9a9c9ccab";
const MAX_FILE: u64 = 1024 * 1024;

/// The entry.json of a jar, only if F-Droid signed it.
pub fn entry(jar: &[u8]) -> anyhow::Result<Vec<u8>> {
    let mut zip = zip::ZipArchive::new(Cursor::new(jar))?;
    let name = zip
        .file_names()
        .flatten()
        .find_map(|name| {
            name.strip_prefix("META-INF/")?
                .strip_suffix(".SF")
                .map(String::from)
        })
        .ok_or_else(|| anyhow::anyhow!("El índice no está firmado."))?;
    let mut read = |name: &str| -> anyhow::Result<Vec<u8>> {
        let mut data = Vec::new();
        zip.by_name(name)?.take(MAX_FILE).read_to_end(&mut data)?;
        Ok(data)
    };
    let signature = read(&format!("META-INF/{name}.RSA"))?;
    let signed = read(&format!("META-INF/{name}.SF"))?;
    let manifest = read("META-INF/MANIFEST.MF")?;
    let entry = read("entry.json")?;

    anyhow::ensure!(
        signer(&signature, &signed).as_deref() == Some(FINGERPRINT),
        "El índice no está firmado por F-Droid."
    );
    // The signature is of a file with the hash of the manifest, which has the hash of each file
    anyhow::ensure!(
        value(&signed, None, "SHA-256-Digest-Manifest") == Some(digest(&manifest))
            && value(&manifest, Some("entry.json"), "SHA-256-Digest") == Some(digest(&entry)),
        "El índice no es el que firmó F-Droid."
    );
    Ok(entry)
}

fn digest(data: &[u8]) -> String {
    STANDARD.encode(Sha256::digest(data))
}

/// A value of the section of a file, or of the main one, in a manifest.
fn value(manifest: &[u8], file: Option<&str>, key: &str) -> Option<String> {
    let text = std::str::from_utf8(manifest).ok()?.replace("\r\n", "\n");
    let find = |section: &str, key: &str| {
        section
            .lines()
            .find_map(|line| line.strip_prefix(key)?.strip_prefix(": ").map(String::from))
    };
    text.split("\n\n")
        .enumerate()
        .find(|(index, section)| match file {
            None => *index == 0,
            Some(file) => find(section, "Name").as_deref() == Some(file),
        })
        .and_then(|(_, section)| find(section, key))
}

/// The SHA-256 of the certificate that signed the data. None if the signature is wrong.
fn signer(signature: &[u8], data: &[u8]) -> Option<String> {
    let options = CRYPT_VERIFY_MESSAGE_PARA {
        cbSize: size_of::<CRYPT_VERIFY_MESSAGE_PARA>() as u32,
        dwMsgAndCertEncodingType: (X509_ASN_ENCODING | PKCS_7_ASN_ENCODING).0,
        ..Default::default()
    };
    let contents = [data.as_ptr()];
    let sizes = [u32::try_from(data.len()).ok()?];
    let mut certificate: *mut CERT_CONTEXT = std::ptr::null_mut();
    unsafe {
        CryptVerifyDetachedMessageSignature(
            &options,
            0,
            signature,
            1,
            contents.as_ptr(),
            sizes.as_ptr(),
            Some(&mut certificate),
        )
        .ok()?;
        let context = certificate.as_ref()?;
        let encoded =
            std::slice::from_raw_parts(context.pbCertEncoded, context.cbCertEncoded as usize);
        let fingerprint = hex(&Sha256::digest(encoded));
        let _ = CertFreeCertificateContext(Some(certificate));
        Some(fingerprint)
    }
}

#[cfg(test)]
mod tests {
    use std::io::Write;

    use super::*;

    /// The real one of F-Droid of 2026-12-26.
    const JAR: &[u8] = include_bytes!("entry.test.jar");

    /// The same jar with a file changed.
    fn with(name: &str, change: impl Fn(&mut Vec<u8>)) -> Vec<u8> {
        let mut from = zip::ZipArchive::new(Cursor::new(JAR)).unwrap();
        let mut to = zip::ZipWriter::new(Cursor::new(Vec::new()));
        for index in 0..from.len() {
            let mut file = from.by_index(index).unwrap();
            let file_name = file.name().unwrap().to_string();
            let mut data = Vec::new();
            file.read_to_end(&mut data).unwrap();
            if file_name == name {
                change(&mut data);
            }
            to.start_file(file_name, zip::write::SimpleFileOptions::default())
                .unwrap();
            to.write_all(&data).unwrap();
        }
        to.finish().unwrap().into_inner()
    }

    #[test]
    fn only_what_f_droid_signed_is_accepted() {
        assert!(entry(JAR).unwrap().starts_with(b"{\"timestamp\""));
        assert!(entry(&with("", |_| {})).is_ok());
        for file in [
            "entry.json",
            "META-INF/MANIFEST.MF",
            "META-INF/CIARANG.SF",
            "META-INF/CIARANG.RSA",
        ] {
            let changed = with(file, |data| {
                let middle = data.len() / 2;
                data[middle] ^= 1;
            });
            assert!(entry(&changed).is_err(), "{file}");
        }
        assert!(entry(b"no").is_err());
    }
}
