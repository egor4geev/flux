//! What a spawned process gets: a proxy key with an empty value removed, a working folder
//! that exists.

use std::path::{Path, PathBuf};

pub(in crate::services::process) fn is_proxy_key(key: &str) -> bool {
    matches!(
        key,
        "HTTPS_PROXY" | "https_proxy" | "HTTP_PROXY" | "http_proxy" | "ALL_PROXY" | "all_proxy"
    )
}

/// Ensures `cwd` is an existing directory before passing it to `Command::current_dir`.
pub(crate) fn safe_cwd(cwd: &Path) -> PathBuf {
    if cwd.is_dir() {
        cwd.to_path_buf()
    } else {
        flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"))
    }
}
