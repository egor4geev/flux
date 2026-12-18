use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::Value;

use crate::services::private::{
    CODEX_HOME_FILE, DISABLED_FEATURES, Known, PrivateSession, THREAD_FILE, create_private_dir,
    default_codex_home, is_safe_id, lock, path_has_parent_refs, private_root,
    remove_thread_artifacts, toml_string,
};

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);

impl PrivateSession {
    /// Creates a fresh 0700 session directory under [`private_root`].
    pub fn create() -> std::io::Result<Self> {
        Self::create_in(&private_root())
    }

    /// Creates a fresh 0700 session directory under `root` (tests pass a temporary root).
    pub fn create_in(root: &Path) -> std::io::Result<Self> {
        create_private_dir(root, true)?;
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or_default();
        let n = NEXT_SESSION.fetch_add(1, Ordering::Relaxed);
        let dir = root.join(format!("{}-{nanos}-{n}", std::process::id()));
        create_private_dir(&dir, false)?;
        create_private_dir(&dir.join("sqlite"), false)?;
        create_private_dir(&dir.join("log"), false)?;
        Ok(Self {
            dir,
            known: Mutex::new(Known::default()),
        })
    }

    /// The session directory.
    pub fn dir(&self) -> &Path {
        &self.dir
    }

    fn sqlite_home(&self) -> PathBuf {
        self.dir.join("sqlite")
    }

    fn log_dir(&self) -> PathBuf {
        self.dir.join("log")
    }

    /// `codex app-server` arguments that keep the process's state out of `CODEX_HOME` (these
    /// stores open before `thread/start`, so they can't go into the thread `config`).
    pub fn app_server_args(&self) -> Vec<String> {
        let mut args = vec![
            "-c".to_string(),
            format!("sqlite_home={}", toml_string(&self.sqlite_home())),
            "-c".to_string(),
            format!("log_dir={}", toml_string(&self.log_dir())),
            "-c".to_string(),
            "history.persistence=\"none\"".to_string(),
            "-c".to_string(),
            "memories.generate_memories=false".to_string(),
            "-c".to_string(),
            "memories.use_memories=false".to_string(),
        ];
        for feature in DISABLED_FEATURES {
            args.push("--disable".to_string());
            args.push(feature.to_string());
        }
        args
    }

    /// Environment for the app-server (`CODEX_SQLITE_HOME` wins over the config key).
    pub fn env(&self) -> Vec<(String, String)> {
        vec![(
            "CODEX_SQLITE_HOME".to_string(),
            self.sqlite_home().to_string_lossy().into_owned(),
        )]
    }

    /// Records the `CODEX_HOME` the app-server reported in `initialize`.
    pub fn record_codex_home(&self, codex_home: Option<&Path>) {
        let home = codex_home
            .map(Path::to_path_buf)
            .or_else(default_codex_home);
        let Some(home) = home else {
            return;
        };
        let _ = fs::write(
            self.dir.join(CODEX_HOME_FILE),
            home.to_string_lossy().as_bytes(),
        );
        lock(&self.known).codex_home = Some(home);
    }

    /// Records the ephemeral thread's id, kept only inside the session directory so a crash
    /// sweep can still find the thread's artifacts.
    pub fn record_thread(&self, thread_id: &str) {
        if !is_safe_id(thread_id) {
            return;
        }
        let _ = fs::write(self.dir.join(THREAD_FILE), thread_id.as_bytes());
        lock(&self.known).thread_id = Some(thread_id.to_string());
    }

    /// Deletes a picture Codex saved for this thread as soon as Flux has read it (the
    /// translator reads `savedPath` while mapping the same notification).
    pub fn discard_generated_image(&self, method: &str, params: &Value) {
        if method != "item/completed" {
            return;
        }
        let item = &params["item"];
        if item["type"].as_str() != Some("imageGeneration") {
            return;
        }
        let Some(path) = item["savedPath"].as_str().filter(|p| !p.is_empty()) else {
            return;
        };
        let Some(home) = lock(&self.known).codex_home.clone() else {
            return;
        };
        let images = home.join("generated_images");
        let path = Path::new(path);
        if path.is_absolute() && path.starts_with(&images) && !path_has_parent_refs(path) {
            let _ = fs::remove_file(path);
        }
    }

    /// Deletes the session directory and the thread's artifacts in `CODEX_HOME`. Idempotent.
    pub fn remove(&self) {
        let (home, thread) = {
            let mut known = lock(&self.known);
            if known.removed {
                return;
            }
            known.removed = true;
            (known.codex_home.clone(), known.thread_id.clone())
        };
        if let (Some(home), Some(thread)) = (home, thread) {
            remove_thread_artifacts(&home, &thread);
        }
        let _ = fs::remove_dir_all(&self.dir);
    }
}

impl Drop for PrivateSession {
    fn drop(&mut self) {
        self.remove();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn session_dir_is_private_and_removed_with_thread_artifacts() {
        let root = tempfile::tempdir().expect("tempdir");
        let home = tempfile::tempdir().expect("codex home");
        let session = PrivateSession::create_in(&root.path().join("codex-private")).expect("dir");
        let dir = session.dir().to_path_buf();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&dir).expect("meta").permissions().mode();
            assert_eq!(mode & 0o777, 0o700);
        }
        session.record_codex_home(Some(home.path()));
        session.record_thread("01a2-thread");
        let images = home.path().join("generated_images/01a2-thread");
        fs::create_dir_all(&images).expect("images");
        fs::write(images.join("a.png"), b"png").expect("png");
        let snapshots = home.path().join("shell_snapshots");
        fs::create_dir_all(&snapshots).expect("snapshots");
        fs::write(snapshots.join("01a2-thread.123.sh"), b"env").expect("snap");
        fs::write(snapshots.join("other-thread.1.sh"), b"env").expect("snap");

        drop(session);
        assert!(!dir.exists());
        assert!(!images.exists());
        assert!(!snapshots.join("01a2-thread.123.sh").exists());
        assert!(snapshots.join("other-thread.1.sh").exists());
    }

    #[test]
    fn discards_only_generated_images_under_codex_home() {
        let root = tempfile::tempdir().expect("tempdir");
        let home = tempfile::tempdir().expect("codex home");
        let session = PrivateSession::create_in(root.path()).expect("dir");
        session.record_codex_home(Some(home.path()));
        let images = home.path().join("generated_images/t1");
        fs::create_dir_all(&images).expect("images");
        let png = images.join("ig_1.png");
        fs::write(&png, b"png").expect("png");
        let outside = root.path().join("keep.png");
        fs::write(&outside, b"png").expect("png");

        let completed = |path: &Path| {
            let item = json!({ "type": "imageGeneration", "savedPath": path.to_string_lossy() });
            json!({ "item": item })
        };
        session.discard_generated_image("item/completed", &completed(&outside));
        session.discard_generated_image("item/started", &completed(&png));
        assert!(outside.exists());
        assert!(png.exists());
        session.discard_generated_image("item/completed", &completed(&png));
        assert!(!png.exists());
    }
}
