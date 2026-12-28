//! Hashes and free disk.

use std::path::Path;

use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::core::HSTRING;

pub fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The free bytes of the disk of a folder that exists.
pub fn free_disk(folder: &Path) -> Option<u64> {
    let mut free = 0u64;
    // SAFETY: `free` outlives the call
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_disk_is_read() {
        assert!(free_disk(&std::env::temp_dir()).is_some_and(|free| free > 0));
        assert_eq!(hex(&[0, 0xab]), "00ab");
    }
}
