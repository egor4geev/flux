//! The path of a merged file as the git hub knows it.

use std::path::{Path, PathBuf};

/// The path as the git hub knows it: canonical, or, for a missing file, its canonical directory and
/// its name.
pub(in crate::editor) fn canonical(path: &Path) -> PathBuf {
    if let Ok(path) = flux_platform::path_style::canonicalize(path) {
        return path;
    }
    match (
        path.parent()
            .and_then(|dir| flux_platform::path_style::canonicalize(dir).ok()),
        path.file_name(),
    ) {
        (Some(dir), Some(name)) => dir.join(name),
        _ => path.to_path_buf(),
    }
}
