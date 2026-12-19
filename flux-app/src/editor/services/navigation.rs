//! Resolving file paths for navigation.

use std::path::{Path, PathBuf};

/// Path for comparing files: canonical, or as is if it can't be resolved.
pub(crate) fn canonical(path: &Path) -> PathBuf {
    flux_platform::path_style::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
}
