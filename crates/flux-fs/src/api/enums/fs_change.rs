//! Changes reported by the project watcher.

use std::path::PathBuf;

/// What changed on disk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FsChange {
    /// These paths changed (created, deleted, renamed — both old and new name — or written). They
    /// are absolute and carry the same prefix as the root passed to [`Watcher::new`]. Events inside
    /// VCS service directories (`.git/…`) and about junk files (`.DS_Store`) are not reported here;
    /// `.gitignore` and `.ignore` are (the excluded set is recomputed from them).
    ///
    /// [`Watcher::new`]: crate::Watcher::new
    Paths(Vec<PathBuf>),
    /// Events were lost (OS queue overflow, watcher error): re-read everything that is shown.
    Rescan,
}
