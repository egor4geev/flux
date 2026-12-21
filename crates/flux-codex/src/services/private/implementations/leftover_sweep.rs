//! The private root, and the sessions a crashed Flux left there swept once per run.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Once;

use crate::services::private::remove_session_dir;

/// Parent directory name of the per-session directories inside Flux's caches folder.
const ROOT_DIR_NAME: &str = "codex-private";

static SWEEP: Once = Once::new();

/// The parent of all per-session directories (`<caches>/codex-private`).
pub fn private_root() -> PathBuf {
    flux_platform::paths::caches_dir()
        .unwrap_or_else(std::env::temp_dir)
        .join(ROOT_DIR_NAME)
}

/// Removes leftovers of hidden sessions whose Flux process is gone, once per process.
pub fn sweep_leftovers_once() {
    SWEEP.call_once(|| sweep_leftovers_in(&private_root()));
}

/// Removes every session directory under `root` whose owner process is no longer running, with
/// the Codex artifacts of the thread it recorded.
pub fn sweep_leftovers_in(root: &Path) {
    let Ok(entries) = fs::read_dir(root) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        let Some(owner) = path
            .file_name()
            .and_then(|name| name.to_str())
            .and_then(owner_pid)
        else {
            continue;
        };
        if flux_platform::process::alive(owner) {
            continue;
        }
        remove_session_dir(&path);
    }
}

/// The Flux pid a session directory name (`<pid>-<nanos>-<n>`) starts with.
fn owner_pid(name: &str) -> Option<u32> {
    name.split('-').next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::private::{CODEX_HOME_FILE, PrivateSession, THREAD_FILE};

    #[test]
    fn sweep_removes_dead_owner_dirs_and_keeps_live_ones() {
        let root = tempfile::tempdir().expect("tempdir");
        let home = tempfile::tempdir().expect("codex home");
        // A crashed session of a process that is gone.
        let dead = root.path().join(format!("{}-1-1", u32::MAX - 1));
        fs::create_dir_all(dead.join("sqlite")).expect("dead dir");
        fs::write(dead.join(THREAD_FILE), "dead-thread").expect("thread");
        fs::write(
            dead.join(CODEX_HOME_FILE),
            home.path().to_string_lossy().as_bytes(),
        )
        .expect("home");
        let images = home.path().join("generated_images/dead-thread");
        fs::create_dir_all(&images).expect("images");
        // A live session of this process.
        let live = PrivateSession::create_in(root.path()).expect("live");
        // Something that isn't a session directory.
        let foreign = root.path().join("notes");
        fs::create_dir_all(&foreign).expect("foreign");

        sweep_leftovers_in(root.path());
        assert!(!dead.exists());
        assert!(!images.exists());
        assert!(live.dir().exists());
        assert!(foreign.exists());
    }
}
