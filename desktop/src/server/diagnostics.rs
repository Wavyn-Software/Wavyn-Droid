//! The report the user sends when something fails: this computer, Android and the end of the log. Without the name of the
//! user of Windows, which is in the paths.

use std::path::{Path, PathBuf};

use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
use winreg::RegKey;
use winreg::enums::HKEY_LOCAL_MACHINE;

use super::{android, files, paths};

/// Of the end of the log.
const LOG_BYTES: usize = 60_000;

pub fn report() -> String {
    let mut lines = vec![
        format!("Wavyn - Droid {}", env!("WAVYN_VERSION")),
        format!("Windows {}", windows_build()),
        format!("Procesador: {}", processor()),
        format!("Memoria: {}", memory()),
        format!(
            "Disco libre: {}",
            files::free_disk(&paths::main())
                .map_or("?".into(), |free| format!("{} GB", free >> 30))
        ),
    ];
    lines.extend(android::diagnostics());
    let log = latest_log(&paths::main().join("logs"))
        .and_then(|file| std::fs::read(file).ok())
        .map(|bytes| tail(&bytes, LOG_BYTES))
        .unwrap_or_default();
    let text = format!("{}\n\n── Registro ──\n{log}", lines.join("\n"));
    match std::env::var("USERPROFILE") {
        Ok(home) => anonymous(&text, &home),
        Err(_) => text,
    }
}

fn registry(path: &str, name: &str) -> String {
    RegKey::predef(HKEY_LOCAL_MACHINE)
        .open_subkey(path)
        .and_then(|key| key.get_value::<String, _>(name))
        .map_or("?".into(), |value| value.trim().to_string())
}

fn windows_build() -> String {
    const PATH: &str = r"SOFTWARE\Microsoft\Windows NT\CurrentVersion";
    format!(
        "{} ({})",
        registry(PATH, "DisplayVersion"),
        registry(PATH, "CurrentBuild")
    )
}

fn processor() -> String {
    let name = registry(
        r"HARDWARE\DESCRIPTION\System\CentralProcessor\0",
        "ProcessorNameString",
    );
    let count = std::thread::available_parallelism().map_or(0, |count| count.get());
    format!("{name} ({count} hilos)")
}

fn memory() -> String {
    let mut status = MEMORYSTATUSEX {
        dwLength: size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // SAFETY: `status` says its size
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return "?".into();
    }
    let gb = |bytes: u64| bytes as f64 / f64::from(1 << 30);
    format!(
        "{:.1} GB, {:.1} GB libres",
        gb(status.ullTotalPhys),
        gb(status.ullAvailPhys)
    )
}

/// The one of the app (`wavyn.<day>.log`): their names go in order.
fn latest_log(folder: &Path) -> Option<PathBuf> {
    std::fs::read_dir(folder)
        .ok()?
        .flatten()
        .map(|entry| entry.path())
        .filter(|path| {
            path.file_name()
                .is_some_and(|name| name.to_string_lossy().starts_with("wavyn."))
        })
        .max()
}

/// The last lines that fit, whole.
fn tail(bytes: &[u8], limit: usize) -> String {
    let Some(cut) = bytes.len().checked_sub(limit).filter(|cut| *cut > 0) else {
        return String::from_utf8_lossy(bytes).into_owned();
    };
    let end = &bytes[cut..];
    let line = end
        .iter()
        .position(|byte| *byte == b'\n')
        .map_or(0, |i| i + 1);
    String::from_utf8_lossy(&end[line..]).into_owned()
}

/// The folder of the user, as it comes in the paths: with one bar, with two (escaped) or with the other one.
fn anonymous(text: &str, home: &str) -> String {
    if home.is_empty() {
        return text.to_string();
    }
    [
        home.replace('\\', r"\\"),
        home.to_string(),
        home.replace('\\', "/"),
    ]
    .iter()
    .fold(text.to_string(), |text, home| {
        text.replace(home.as_str(), "%USERPROFILE%")
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_user_is_not_in_it() {
        let text = r#"C:\Users\Ana B\x "C:\\Users\\Ana B\\y" C:/Users/Ana B/z"#;
        assert_eq!(
            anonymous(text, r"C:\Users\Ana B"),
            r#"%USERPROFILE%\x "%USERPROFILE%\\y" %USERPROFILE%/z"#
        );
    }

    #[test]
    fn only_whole_lines() {
        assert_eq!(tail(b"one\ntwo\nthree", 8), "three");
        assert_eq!(tail(b"one", 8), "one");
    }

    #[test]
    fn it_is_always_made() {
        assert!(report().starts_with("Wavyn - Droid "));
    }
}
