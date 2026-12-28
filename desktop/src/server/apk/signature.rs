//! The certificate an APK is signed with: its SHA-256 tells whether two APKs are of the same developer. It only reads it;
//! Android checks that the signature is right when it installs the app.

use std::io::{Read, Seek, SeekFrom};

use sha2::{Digest, Sha256};

use super::chunks::u32_at;

const MAGIC: &[u8] = b"APK Sig Block 42";
const V2: u32 = 0x7109_871a;
const V3: u32 = 0xf053_68c0;
const MAX_BLOCK: u64 = 64 * 1024 * 1024;

pub fn fingerprint(certificate: &[u8]) -> String {
    Sha256::digest(certificate)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// The certificate of the signature v2 or v3 (the block before the central directory of the zip).
pub fn from_block(file: &mut (impl Read + Seek), central_directory: u64) -> Option<Vec<u8>> {
    let footer = central_directory.checked_sub(24)?;
    file.seek(SeekFrom::Start(footer)).ok()?;
    let mut end = [0u8; 24];
    file.read_exact(&mut end).ok()?;
    if &end[8..] != MAGIC {
        return None;
    }
    let size = u64::from_le_bytes(end[..8].try_into().ok()?);
    if !(24..=MAX_BLOCK).contains(&size) {
        return None;
    }
    // The size doesn't count itself at the start of the block, nor is the footer a pair
    file.seek(SeekFrom::Start(central_directory.checked_sub(size)?))
        .ok()?;
    let mut pairs = vec![0u8; (size - 24) as usize];
    file.read_exact(&mut pairs).ok()?;

    let (mut v2, mut v3) = (None, None);
    let mut rest = pairs.as_slice();
    while rest.len() >= 12 {
        let length = usize::try_from(u64::from_le_bytes(rest[..8].try_into().ok()?)).ok()?;
        let pair = rest.get(8..8usize.checked_add(length)?)?;
        match u32_at(pair, 0)? {
            V2 => v2 = certificate(&pair[4..]),
            V3 => v3 = certificate(&pair[4..]),
            _ => {}
        }
        rest = &rest[8 + length..];
    }
    v3.or(v2)
}

/// What a length (4 bytes) says that comes next, and what is after it.
fn prefixed(data: &[u8]) -> Option<(&[u8], &[u8])> {
    let end = 4usize.checked_add(u32_at(data, 0)? as usize)?;
    Some((data.get(4..end)?, &data[end..]))
}

/// signers > signer > signed data > (digests, certificates) > certificate: the first of each.
fn certificate(block: &[u8]) -> Option<Vec<u8>> {
    let (signers, _) = prefixed(block)?;
    let (signer, _) = prefixed(signers)?;
    let (signed, _) = prefixed(signer)?;
    let (_digests, rest) = prefixed(signed)?;
    let (certificates, _) = prefixed(rest)?;
    let (certificate, _) = prefixed(certificates)?;
    Some(certificate.to_vec())
}

/// Its tag, its content, all of it and what comes after.
type Element<'a> = (u8, &'a [u8], &'a [u8], &'a [u8]);

fn der(data: &[u8]) -> Option<Element<'_>> {
    let tag = *data.first()?;
    let first = *data.get(1)? as usize;
    let (length, header) = if first < 0x80 {
        (first, 2)
    } else {
        let bytes = first & 0x7f;
        if bytes == 0 || bytes > 4 {
            return None;
        }
        let length = data
            .get(2..2 + bytes)?
            .iter()
            .fold(0usize, |n, b| n << 8 | *b as usize);
        (length, 2 + bytes)
    };
    let end = header.checked_add(length)?;
    Some((tag, data.get(header..end)?, &data[..end], &data[end..]))
}

/// The certificate of the signature v1 (META-INF/*.RSA, PKCS #7). Only when there is a single one: with more, which one
/// signs would have to be worked out.
pub fn from_pkcs7(data: &[u8]) -> Option<Vec<u8>> {
    let (_, content_info, _, _) = der(data)?;
    let (_, _, _, rest) = der(content_info)?;
    let (_, explicit, _, _) = der(rest)?;
    let (_, mut signed_data, _, _) = der(explicit)?;
    while !signed_data.is_empty() {
        let (tag, content, _, rest) = der(signed_data)?;
        if tag == 0xa0 {
            let (_, _, certificate, others) = der(content)?;
            return others.is_empty().then(|| certificate.to_vec());
        }
        signed_data = rest;
    }
    None
}
