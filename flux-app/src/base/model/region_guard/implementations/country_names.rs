//! Countries in words: the name of a country code and its flag.

use flux_agent::region;

/// "Finland (FI)" in the language of the interface; the code alone when the system has no name.
pub fn country_label(code: &str) -> String {
    match country_name(code) {
        Some(name) => format!("{name} ({code})"),
        None => code.to_string(),
    }
}

/// The flag of a country: 🇫🇮.
pub fn flag(code: &str) -> String {
    region::flag(code)
}

#[cfg(target_os = "macos")]
pub fn country_name(code: &str) -> Option<String> {
    use core_foundation::base::TCFType;
    use core_foundation::string::{CFString, CFStringRef};
    use core_foundation_sys::base::{CFRelease, kCFAllocatorDefault};
    use core_foundation_sys::locale::{
        CFLocaleCopyDisplayNameForPropertyValue, CFLocaleCreate, kCFLocaleCountryCode,
    };

    let code = region::normalize(code)?;
    let language = CFString::new(crate::i18n::lang_code());
    let value = CFString::new(&code);
    // SAFETY: the locale is created and released here; the name comes with the create rule.
    unsafe {
        let locale = CFLocaleCreate(kCFAllocatorDefault, language.as_concrete_TypeRef());
        if locale.is_null() {
            return None;
        }
        let name: CFStringRef = CFLocaleCopyDisplayNameForPropertyValue(
            locale,
            kCFLocaleCountryCode,
            value.as_concrete_TypeRef(),
        );
        CFRelease(locale.cast());
        if name.is_null() {
            return None;
        }
        Some(CFString::wrap_under_create_rule(name).to_string())
    }
}

#[cfg(windows)]
pub fn country_name(code: &str) -> Option<String> {
    use windows_sys::Win32::Globalization::{GEO_FRIENDLYNAME, GetGeoInfoEx};

    let code = region::normalize(code)?;
    let interface = crate::i18n::lang_code();
    let same_language = crate::i18n::system_languages()
        .first()
        .and_then(|tag| tag.split(['-', '_']).next())
        .is_some_and(|primary| primary.eq_ignore_ascii_case(interface));
    if !same_language {
        return None;
    }
    let location: Vec<u16> = code.encode_utf16().chain(Some(0)).collect();
    let mut name = [0u16; 128];
    // SAFETY: a NUL-terminated code; the call writes at most the buffer's length.
    let len = unsafe {
        GetGeoInfoEx(
            location.as_ptr(),
            GEO_FRIENDLYNAME,
            name.as_mut_ptr(),
            name.len() as i32,
        )
    };
    let len = usize::try_from(len).ok().filter(|&len| len > 0)?;
    let name = String::from_utf16_lossy(&name[..len.min(name.len())]);
    let name = name.trim_end_matches('\0').trim();
    (!name.is_empty()).then(|| name.to_string())
}

#[cfg(not(any(target_os = "macos", windows)))]
pub fn country_name(_code: &str) -> Option<String> {
    None
}

#[cfg(test)]
mod tests {
    #[cfg(target_os = "macos")]
    use super::*;

    #[cfg(target_os = "macos")]
    #[test]
    fn countries_have_names() {
        assert_eq!(country_name("FI").as_deref(), Some("Finland"));
        assert_eq!(country_name("XX"), None);
        assert_eq!(country_label("FI"), "Finland (FI)");
    }
}
