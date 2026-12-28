//! The language and the time zone of Windows, as Android names them.

use windows::Win32::Globalization::{
    GetUserDefaultLocaleName, MAX_LOCALE_NAME, UErrorCode, ucal_getTimeZoneIDForWindowsID,
};
use windows::Win32::System::Time::{
    DYNAMIC_TIME_ZONE_INFORMATION, GetDynamicTimeZoneInformation, TIME_ZONE_ID_INVALID,
};

fn text(units: &[u16]) -> String {
    let end = units.iter().position(|u| *u == 0).unwrap_or(units.len());
    String::from_utf16_lossy(&units[..end])
}

/// Such as es-ES.
pub fn locale() -> Option<String> {
    let mut name = [0u16; MAX_LOCALE_NAME as usize];
    let length = unsafe { GetUserDefaultLocaleName(&mut name) };
    let name = text(&name);
    (length > 1 && is_plain(&name)).then_some(name)
}

/// Such as Europe/Madrid. Windows has one zone for several places: the country says which.
pub fn time_zone() -> Option<String> {
    let mut zone = DYNAMIC_TIME_ZONE_INFORMATION::default();
    if unsafe { GetDynamicTimeZoneInformation(&mut zone) } == TIME_ZONE_ID_INVALID {
        return None;
    }
    let locale = locale().unwrap_or_default();
    let country = locale.rsplit('-').next().filter(|c| c.len() == 2);
    iana(&text(&zone.TimeZoneKeyName), country.unwrap_or("001"))
}

fn iana(windows: &str, country: &str) -> Option<String> {
    let zone: Vec<u16> = windows.encode_utf16().collect();
    let country = std::ffi::CString::new(country).ok()?;
    let mut name = [0u16; 128];
    let mut error = UErrorCode(0);
    unsafe {
        ucal_getTimeZoneIDForWindowsID(
            zone.as_ptr(),
            zone.len() as i32,
            windows::core::PCSTR(country.as_ptr().cast()),
            name.as_mut_ptr(),
            name.len() as i32,
            &mut error,
        );
    }
    let name = text(&name);
    // Above zero they are errors; below, warnings
    (error.0 <= 0 && is_plain(&name)).then_some(name)
}

/// These go in a command of Android.
fn is_plain(text: &str) -> bool {
    !text.is_empty()
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "-_/+".contains(c))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_country_says_which_zone_it_is() {
        let zone = |windows, country| iana(windows, country).unwrap();
        assert_eq!(zone("GMT Standard Time", "ES"), "Atlantic/Canary");
        assert_eq!(zone("GMT Standard Time", "GB"), "Europe/London");
        assert_eq!(zone("Romance Standard Time", "ES"), "Europe/Madrid");
        assert_eq!(iana("Nowhere", "ES"), None);
    }
}
