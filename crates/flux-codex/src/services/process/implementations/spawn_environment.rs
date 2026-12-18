//! What a spawned app-server gets: a working folder that exists.

use std::path::{Path, PathBuf};

/// Ensures `cwd` is an existing directory before passing it to `Command::current_dir`.
pub(crate) fn safe_cwd(cwd: &Path) -> PathBuf {
    if cwd.is_dir() {
        cwd.to_path_buf()
    } else {
        flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"))
    }
}
