//! Cutting a text to its limit and the time now, for the automation values.

use std::time::{SystemTime, UNIX_EPOCH};

pub(in crate::services::host::automation) fn clamp_chars(text: &str, max_chars: usize) -> String {
    let trimmed = text.trim();
    if trimmed.chars().count() <= max_chars {
        return trimmed.to_string();
    }
    trimmed.chars().take(max_chars).collect()
}

pub(in crate::services::host::automation) fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}
