//! Watching a repository: its working tree (files saved, created, deleted — the status changes) and
//! its git directory (a commit, a checkout or a reset in a terminal moves HEAD, rewrites the index or
//! refs — the status and the HEAD versions change). One recursive FSEvents stream per directory; the
//! git directory gets its own when it lies outside the working tree (linked worktrees, submodules).
//!
//! Of the git directory, only what changes the status or HEAD is reported: `HEAD`, `index`,
//! `packed-refs`, `refs/…`, `config` (the upstream), and the markers of an operation in progress
//! (`MERGE_HEAD`, `rebase-merge/`…). Locks, objects, logs and Flux's own temporary index are noise.

/// The structs, one per file.
mod structs {
    pub(super) mod classifier;
    pub(super) mod repo_watcher;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod classifier;
    pub(super) mod path_filter;
    mod repo_watcher;
}

pub use crate::api::RepoEvent;
use implementations::path_filter::relevant_git_path;
use structs::classifier::Classifier;
pub use structs::repo_watcher::RepoWatcher;
