//! Hidden (ephemeral) ChatGPT sessions that leave no traces on disk (ADR-046).
//!
//! A hidden chat or a private automation step runs an ephemeral Codex thread (no rollout file)
//! in an app-server whose own state is pointed away from `CODEX_HOME`:
//!
//! - SQLite databases (`state_*`, `logs_*`, `memories_*`, `goals_*`, `queue_*`) and the log
//!   directory go to a private per-session directory (0700) that is deleted when the session
//!   closes, is killed, or its app-server exits;
//! - memories, the memory tool, shell snapshots and image generation are switched off both for
//!   the process (`--disable`) and for the thread (dotted `config` keys, so the user's other
//!   features stay as they are), message history persistence is off;
//! - a generated picture that still lands in `CODEX_HOME/generated_images` is deleted as soon as
//!   Flux has read it, and the thread's picture folder and shell snapshots go with the session.
//!
//! `auth.json` stays in the default `CODEX_HOME`: a copied one would rotate the refresh token in
//! the copy and sign the user out of the real one.
//!
//! The per-session directories live under one well-known parent named after the owning Flux
//! process; [`sweep_leftovers_once`] removes the ones whose owner is gone (Flux or Codex died
//! mid-turn) together with the artifacts of the thread recorded inside them.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::Once;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use serde_json::{Map, Value, json};

/// Parent directory name of the per-session directories inside Flux's caches folder.
const ROOT_DIR_NAME: &str = "codex-private";
/// File inside a session directory holding the Codex thread id (for crash cleanup only).
const THREAD_FILE: &str = "thread";
/// File inside a session directory holding the `CODEX_HOME` reported by the app-server.
const CODEX_HOME_FILE: &str = "codex-home";
/// Codex features that write conversation-derived data under `CODEX_HOME`.
const DISABLED_FEATURES: [&str; 4] = [
    "memories",
    "memory_tool",
    "shell_snapshot",
    "image_generation",
];

static NEXT_SESSION: AtomicU64 = AtomicU64::new(1);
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

/// A hidden session's private state directory; deleted on [`PrivateSession::remove`] or drop.
#[derive(Debug)]
pub struct PrivateSession {
    dir: PathBuf,
    /// `CODEX_HOME` and the thread id once known, for removing the thread's artifacts.
    known: Mutex<Known>,
}

#[derive(Debug, Default)]
struct Known {
    codex_home: Option<PathBuf>,
    thread_id: Option<String>,
    removed: bool,
}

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

/// Thread-level `config` overrides for a hidden session, as dotted keys so the user's other
/// `[features]` and `[memories]` settings are not replaced.
pub fn thread_config_overrides() -> Map<String, Value> {
    let mut config = Map::new();
    for feature in DISABLED_FEATURES {
        config.insert(format!("features.{feature}"), json!(false));
    }
    config.insert("memories.generate_memories".into(), json!(false));
    config.insert("memories.use_memories".into(), json!(false));
    config.insert("history.persistence".into(), json!("none"));
    config
}

/// Merges [`thread_config_overrides`] into `thread/start` params.
pub fn apply_thread_config(params: &mut Value) {
    let Some(object) = params.as_object_mut() else {
        return;
    };
    let config = object
        .entry("config")
        .or_insert_with(|| Value::Object(Map::new()));
    if !config.is_object() {
        *config = Value::Object(Map::new());
    }
    if let Some(config) = config.as_object_mut() {
        // A nested `features` table would replace the process's `--disable` list (measured on
        // Codex CLI 0.178), so fold it into dotted keys first.
        if let Some(Value::Object(features)) = config.remove("features") {
            for (key, value) in features {
                config.insert(format!("features.{key}"), value);
            }
        }
        config.extend(thread_config_overrides());
    }
}

/// Removes a crashed or closed session directory with its thread's artifacts.
fn remove_session_dir(dir: &Path) {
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
fn remove_thread_artifacts(codex_home: &Path, thread_id: &str) {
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
fn default_codex_home() -> Option<PathBuf> {
    std::env::var_os("CODEX_HOME")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .or_else(|| flux_platform::paths::home().map(|home| home.join(".codex")))
}

fn is_safe_id(id: &str) -> bool {
    !id.is_empty()
        && id.len() <= 128
        && id
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}

fn path_has_parent_refs(path: &Path) -> bool {
    path.components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
}

/// A TOML basic string for a `-c key=value` override.
fn toml_string(path: &Path) -> String {
    Value::String(path.to_string_lossy().into_owned()).to_string()
}

/// Creates `dir` readable only by the user (an existing parent is accepted as is).
fn create_private_dir(dir: &Path, allow_existing: bool) -> std::io::Result<()> {
    let mut builder = fs::DirBuilder::new();
    builder.recursive(allow_existing);
    #[cfg(unix)]
    {
        use std::os::unix::fs::DirBuilderExt;
        builder.mode(0o700);
    }
    builder.create(dir)
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
}

#[cfg(test)]
mod tests {
    use super::*;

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

    #[test]
    fn args_and_thread_config_turn_off_disk_writers() {
        let root = tempfile::tempdir().expect("tempdir");
        let session = PrivateSession::create_in(root.path()).expect("dir");
        let args = session.app_server_args().join(" ");
        assert!(args.contains(&format!(
            "sqlite_home={}",
            toml_string(&session.dir().join("sqlite"))
        )));
        assert!(args.contains("log_dir="));
        for feature in DISABLED_FEATURES {
            assert!(args.contains(&format!("--disable {feature}")));
        }
        assert_eq!(session.env()[0].0, "CODEX_SQLITE_HOME");

        let mut params = json!({
            "ephemeral": true,
            "config": { "features": { "image_generation": false }, "mcp_servers": {} },
        });
        apply_thread_config(&mut params);
        let config = params["config"].as_object().expect("config");
        assert!(config.get("features").is_none());
        assert_eq!(config["features.shell_snapshot"], false);
        assert_eq!(config["features.memories"], false);
        assert_eq!(config["features.image_generation"], false);
        assert_eq!(config["history.persistence"], "none");
        assert!(config.contains_key("mcp_servers"));
    }
}
