//! Countries in words: the name of a country code and its flag.

use flux_agent::region;

use crate::base::services::region_guard::country_name;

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
