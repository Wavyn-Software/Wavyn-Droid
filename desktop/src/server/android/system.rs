//! Windows: the free memory and disk, and the job that closes the emulator with the app.

use std::path::Path;
use std::sync::OnceLock;

use windows::Win32::Foundation::HANDLE;
use windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW;
use windows::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation,
    SetInformationJobObject,
};
use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use windows::core::{HSTRING, PCWSTR};

const MB: u64 = 1024 * 1024;

/// The memory of the computer in MB: total and free.
pub fn memory() -> (u64, u64) {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: the struct has its size set, as the function asks
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return (0, 0);
    }
    (status.ullTotalPhys / MB, status.ullAvailPhys / MB)
}

/// The free bytes of the disk of a folder that exists.
pub fn free_disk(folder: &Path) -> Option<u64> {
    let mut free = 0u64;
    // SAFETY: `free` outlives the call
    unsafe { GetDiskFreeSpaceExW(&HSTRING::from(folder), Some(&mut free), None, None) }.ok()?;
    Some(free)
}

/// Ties a process (and the ones it opens) to this app: Windows ends them when the app ends, also if it crashes, so an
/// emulator without a window is never left behind taking memory.
pub fn close_with_app(process: std::os::windows::io::RawHandle) -> anyhow::Result<()> {
    static JOB: OnceLock<Option<usize>> = OnceLock::new();
    let job = JOB.get_or_init(|| match create_job() {
        // Never closed: Windows closes it with the app, and that ends the processes
        Ok(job) => Some(job.0 as usize),
        Err(e) => {
            tracing::error!("[Android] No se pudo crear el grupo de procesos: {e}");
            None
        }
    });
    let job = job.ok_or_else(|| anyhow::anyhow!("sin grupo de procesos"))?;
    // SAFETY: both handles are open
    unsafe { AssignProcessToJobObject(HANDLE(job as _), HANDLE(process)) }?;
    Ok(())
}

fn create_job() -> windows::core::Result<HANDLE> {
    // SAFETY: the information is the struct of its class, with its size
    unsafe {
        let job = CreateJobObjectW(None, PCWSTR::null())?;
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        SetInformationJobObject(
            job,
            JobObjectExtendedLimitInformation,
            (&raw const limits).cast(),
            size_of_val(&limits) as u32,
        )?;
        Ok(job)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_memory_and_the_disk_are_read() {
        let (total, free) = memory();
        assert!(total > 0 && free <= total);
        assert!(free_disk(&std::env::temp_dir()).is_some());
    }

    #[test]
    fn a_process_joins_the_job() {
        use std::os::windows::io::AsRawHandle;
        let mut child = std::process::Command::new("cmd.exe")
            .args(["/c", "ping -n 5 127.0.0.1 >nul"])
            .spawn()
            .unwrap();
        let joined = close_with_app(child.as_raw_handle());
        let _ = child.kill();
        let _ = child.wait();
        joined.unwrap();
    }
}
