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

/// The structs, one per file.
mod structs {
    pub(super) mod known_thread;
    pub(super) mod private_session;
}
/// The code: the methods of the session (named as its file), the sweep of leftovers, the thread
/// config overrides, the removal of a session's files, the private folders and the lock.
mod implementations {
    pub(super) mod leftover_sweep;
    pub(super) mod private_dirs;
    mod private_session;
    pub(super) mod session_removal;
    pub(super) mod thread_config;
    pub(super) mod thread_sync;
}

pub use implementations::leftover_sweep::{private_root, sweep_leftovers_in, sweep_leftovers_once};
use implementations::private_dirs::create_private_dir;
use implementations::session_removal::{
    CODEX_HOME_FILE, THREAD_FILE, default_codex_home, is_safe_id, path_has_parent_refs,
    remove_session_dir, remove_thread_artifacts,
};
use implementations::thread_config::{DISABLED_FEATURES, toml_string};
pub use implementations::thread_config::{apply_thread_config, thread_config_overrides};
use implementations::thread_sync::lock;
use structs::known_thread::Known;
pub use structs::private_session::PrivateSession;
