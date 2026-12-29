//! The language of the app and the time zone of Windows, as Android names them.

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

/// The language of the app, such as es-ES: with the country of Windows if it is in the same language.
pub fn locale() -> String {
    locale_in(crate::i18n::language(), windows_locale())
}

fn locale_in(language: &str, windows: Option<String>) -> String {
    let same = windows.filter(|locale| locale.split('-').next() == Some(language));
    same.unwrap_or_else(|| match language {
        "es" => "es-ES".to_string(),
        "en" => "en-US".to_string(),
        other => other.to_string(),
    })
}

fn windows_locale() -> Option<String> {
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
    let locale = windows_locale().unwrap_or_default();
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
    fn android_is_in_the_language_of_the_app() {
        let locale = |language, windows: &str| locale_in(language, Some(windows.to_string()));
        assert_eq!(locale("es", "es-MX"), "es-MX");
        assert_eq!(locale("es", "en-GB"), "es-ES");
        assert_eq!(locale("en", "es-ES"), "en-US");
        assert_eq!(locale_in("en", None), "en-US");
    }

    #[test]
    fn the_country_says_which_zone_it_is() {
        let zone = |windows, country| iana(windows, country).unwrap();
        assert_eq!(zone("GMT Standard Time", "ES"), "Atlantic/Canary");
        assert_eq!(zone("GMT Standard Time", "GB"), "Europe/London");
        assert_eq!(zone("Romance Standard Time", "ES"), "Europe/Madrid");
        assert_eq!(iana("Nowhere", "ES"), None);
    }
}
