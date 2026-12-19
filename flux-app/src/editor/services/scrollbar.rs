//! What scenarios set for the scrollbar: `FLUX_SCENARIO_SCROLLBAR`, read once.

// --- Scenarios ---

/// `FLUX_SCENARIO_SCROLLBAR=always`: the thumbs always show (as with legacy scroll bars), so shots
/// have them.
#[cfg(feature = "scenario")]
pub(in crate::editor) fn scenario_always() -> bool {
    scenario_setting().is_some_and(|setting| setting.split(',').any(|part| part == "always"))
}

#[cfg(feature = "scenario")]
pub(in crate::editor) fn scenario_setting() -> Option<&'static str> {
    static SETTING: std::sync::OnceLock<Option<String>> = std::sync::OnceLock::new();
    SETTING
        .get_or_init(|| std::env::var("FLUX_SCENARIO_SCROLLBAR").ok())
        .as_deref()
}
