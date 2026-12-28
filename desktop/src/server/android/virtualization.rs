//! Whether Windows lets a virtual machine run, and what to turn on if it doesn't.

use std::ffi::c_void;

use windows::Win32::Foundation::FreeLibrary;
use windows::Win32::System::LibraryLoader::{
    GetProcAddress, LOAD_LIBRARY_SEARCH_SYSTEM32, LoadLibraryExW,
};
use windows::Win32::System::Threading::{IsProcessorFeaturePresent, PF_VIRT_FIRMWARE_ENABLED};
use windows::core::{BOOL, HRESULT, s, w};

use crate::i18n::tr;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Virtualization {
    Ready,
    /// Off in the BIOS.
    Firmware,
    /// «Windows Hypervisor Platform» is off.
    Windows,
}

type GetCapability = unsafe extern "system" fn(i32, *mut c_void, u32, *mut u32) -> HRESULT;

pub fn check() -> Virtualization {
    let firmware = unsafe { IsProcessorFeaturePresent(PF_VIRT_FIRMWARE_ENABLED) }.as_bool();
    decide(has_hypervisor(), firmware)
}

/// With the hypervisor running, the processor no longer says whether the BIOS allows it: it does.
fn decide(hypervisor: bool, firmware: bool) -> Virtualization {
    match (hypervisor, firmware) {
        (true, _) => Virtualization::Ready,
        (false, true) => Virtualization::Windows,
        (false, false) => Virtualization::Firmware,
    }
}

/// The library of the hypervisor may not be in this Windows: it is opened only here.
fn has_hypervisor() -> bool {
    const HYPERVISOR_PRESENT: i32 = 0;
    unsafe {
        let Ok(library) =
            LoadLibraryExW(w!("WinHvPlatform.dll"), None, LOAD_LIBRARY_SEARCH_SYSTEM32)
        else {
            return false;
        };
        let mut present = BOOL(0);
        let answer = GetProcAddress(library, s!("WHvGetCapability")).map(|function| {
            // SAFETY: the signature of WHvGetCapability (WinHvPlatform.h); this capability is a BOOL
            let get: GetCapability = std::mem::transmute(function);
            get(
                HYPERVISOR_PRESENT,
                (&raw mut present).cast(),
                size_of::<BOOL>() as u32,
                std::ptr::null_mut(),
            )
        });
        let _ = FreeLibrary(library);
        answer.is_some_and(|result| result.is_ok()) && present.as_bool()
    }
}

/// Fails with what the user has to do.
pub fn ensure() -> anyhow::Result<()> {
    match check() {
        Virtualization::Ready => Ok(()),
        Virtualization::Firmware => anyhow::bail!(tr!("droid.desktop.android.virtualizationBios")),
        Virtualization::Windows => {
            anyhow::bail!(tr!("droid.desktop.android.virtualizationWindows"))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_says_what_is_missing() {
        assert_eq!(decide(true, false), Virtualization::Ready);
        assert_eq!(decide(false, true), Virtualization::Windows);
        assert_eq!(decide(false, false), Virtualization::Firmware);
        // It answers in any Windows
        check();
    }
}
