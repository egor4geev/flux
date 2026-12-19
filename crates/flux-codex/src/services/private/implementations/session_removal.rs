//! A session's folder removed with its thread's artifacts, and the checks of ids and paths
//! that keep the removal inside them.

use std::fs;
use std::path::{Path, PathBuf};

/// File inside a session directory holding the Codex thread id (for crash cleanup only).
pub(in crate::services::private) const THREAD_FILE: &str = "thread";

/// File inside a session directory holding the `CODEX_HOME` reported by the app-server.
pub(in crate::services::private) const CODEX_HOME_FILE: &str = "codex-home";

/// Removes a crashed or closed session directory with its thread's artifacts.
pub(in crate::services::private) fn remove_session_dir(dir: &Path) {
    let thread = fs::read_to_string(dir.join(THREAD_FILE))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| is_safe_id(s));
    let home = fs::read_to_string(dir.join(CODEX_HOME_FILE))
        .ok()
        .map(|s| PathBuf::from(s.trim()))
        .filter(|p| p.is_absolute())
        .or_else(default_codex_home);
    if let (Some(home), Some(thread)) = (home, thread) {
        remove_thread_artifacts(&home, &thread);
    }
    let _ = fs::remove_dir_all(dir);
}

/// Deletes `generated_images/<thread>/` and `shell_snapshots/<thread>.*` under `codex_home`.
pub(in crate::services::private) fn remove_thread_artifacts(codex_home: &Path, thread_id: &str) {
    if !is_safe_id(thread_id) {
        return;
    }
    let _ = fs::remove_dir_all(codex_home.join("generated_images").join(thread_id));
    let prefix = format!("{thread_id}.");
    if let Ok(entries) = fs::read_dir(codex_home.join("shell_snapshots")) {
        for entry in entries.flatten() {
            if entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.starts_with(&prefix))
            {
                let _ = fs::remove_file(entry.path());
            }
        }
    }
}

/// `CODEX_HOME` as Codex resolves it when the app-server didn't report one.
pub(in crate::services::private) fn default_codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| flux_platform::paths::home().map(|home| home.join(".codex")))
}

pub(in crate::services::private) fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

pub(in crate::services::private) fn path_has_parent_refs(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
}
