use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_git::{BlobReader, Operation, Refs, Repo, RepoStatus, RepoWatcher, Stash};
use gpui::Task;

/// A repository of the window.
pub struct GitRepo {
    pub repo: Repo,
    /// The latest `git status`; empty until the first one comes.
    pub status: Arc<RepoStatus>,
    pub(in crate::git::model::store) blobs: Arc<BlobReader>,
    /// HEAD versions read so far, by relative path (`None`: not in HEAD, binary or too large).
    pub(in crate::git::model::store) bases: HashMap<String, Option<Arc<str>>>,
    /// HEAD when the bases were read: a new one drops them.
    pub(in crate::git::model::store) bases_head: Option<String>,
    /// `git status` is running; `stale` — events came meanwhile, run again after it.
    pub(in crate::git::model::store) refreshing: bool,
    pub(in crate::git::model::store) stale: bool,
    /// How long the last `git status` took: the watcher waits twice that between runs, so a huge
    /// repository isn't re-read back to back while a build writes files.
    pub(in crate::git::model::store) last_duration: Duration,
    /// Ignored files and directories (absolute): changes inside them don't start a refresh.
    pub(in crate::git::model::store) ignored: Arc<HashSet<PathBuf>>,
    pub(in crate::git::model::store) ignored_reading: bool,
    pub(in crate::git::model::store) ignored_read_at: Option<Instant>,
    /// Refreshes in a row that changed nothing: after a few, the ignored set is read again (a build
    /// made a new ignored directory).
    pub(in crate::git::model::store) idle_refreshes: u32,
    /// Wholly untracked directories (absolute).
    pub(in crate::git::model::store) untracked_dirs: Arc<Vec<PathBuf>>,
    /// The operation in progress (merge, rebase…), read with every status.
    pub operation: Arc<Operation>,
    /// Branches, tags, remotes and recent branches; empty until the first read.
    pub refs: Arc<Refs>,
    pub(in crate::git::model::store) refs_reading: bool,
    pub(in crate::git::model::store) refs_stale: bool,
    /// The stashes, once someone asked for them (the Stash tab); re-read when refs change.
    pub(in crate::git::model::store) stashes: Option<Arc<Vec<Stash>>>,
    pub(in crate::git::model::store) stashes_reading: bool,
    /// An operation of the store runs in the repository: another one waits for it to end.
    pub(in crate::git::model::store) busy: bool,
    pub(in crate::git::model::store) _watcher: Option<RepoWatcher>,
    pub(in crate::git::model::store) _watch_task: Task<()>,
}
