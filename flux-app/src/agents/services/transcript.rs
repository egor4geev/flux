//! Transcript scenario settings and generated image files.
use std::path::PathBuf;

/// UI scenarios can't click: `FLUX_SCENARIO_CLAUDE_EXPANDED=1` shows every row expanded.
#[cfg(feature = "scenario")]
pub(in crate::agents) fn expand_all() -> bool {
    std::env::var_os("FLUX_SCENARIO_CLAUDE_EXPANDED").is_some_and(|value| !value.is_empty())
}

#[cfg(not(feature = "scenario"))]
pub(in crate::agents) fn expand_all() -> bool {
    false
}

/// Checks the saved image path on the UI thread while rendering its card.
pub(in crate::agents) fn existing_image_file(saved_path: &Option<PathBuf>) -> Option<PathBuf> {
    saved_path.as_ref().filter(|path| path.is_file()).cloned()
}
