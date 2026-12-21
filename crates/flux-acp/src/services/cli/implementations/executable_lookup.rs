//! Where the CLI's executable is looked for: the override variable, `PATH`, the standard
//! install folders.

use std::env;
use std::path::{Path, PathBuf};

/// Environment variable overriding the `agy` executable path (used in tests and UI scenarios).
pub const AGY_PATH_ENV: &str = "FLUX_AGY_PATH";

pub(in crate::services::cli) fn is_executable(path: &Path) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        meta.is_file() && meta.permissions().mode() & 0o111 != 0
    }
    #[cfg(not(unix))]
    {
        meta.is_file()
    }
}

pub(in crate::services::cli) fn find_in_path(name: &str) -> Option<PathBuf> {
    let paths = env::var_os("PATH")?;
    for dir in env::split_paths(&paths) {
        let candidate = dir.join(name);
        if is_executable(&candidate) {
            return Some(candidate);
        }
    }
    None
}

pub(in crate::services::cli) fn standard_dirs() -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(home) = flux_platform::paths::home() {
        dirs.push(home.join(".local/bin"));
        dirs.push(home.join(".antigravity/bin"));
        #[cfg(windows)]
        {
            if let Some(local_app_data) = env::var_os("LOCALAPPDATA") {
                let base = PathBuf::from(local_app_data);
                dirs.push(base.join("Programs/antigravity"));
                dirs.push(base.join("antigravity"));
            }
            if let Some(app_data) = env::var_os("APPDATA") {
                dirs.push(PathBuf::from(app_data).join("npm"));
            }
        }
    }
    #[cfg(not(windows))]
    {
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
        dirs.push(PathBuf::from("/usr/local/bin"));
    }
    dirs
}
