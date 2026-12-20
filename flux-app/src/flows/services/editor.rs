//! Project directories added to an automation group.

use std::path::PathBuf;

/// Expand a home-relative path and check the folder on the editor thread.
pub(in crate::flows) fn project_directory(trimmed: &str) -> Option<PathBuf> {
    let path = if let Some(rest) = trimmed.strip_prefix("~/")
        && let Some(home) = flux_platform::paths::home()
    {
        home.join(rest)
    } else {
        PathBuf::from(trimmed)
    };
    path.is_dir().then_some(path)
}
