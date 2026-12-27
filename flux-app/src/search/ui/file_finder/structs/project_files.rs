use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_search::{PathMatcher, WalkSummary};
use gpui::{Entity, Task};

use crate::git::GitStore;

/// The project as the file finder sees it when it opens. The paths are inside the root.
pub(in crate::search::ui::file_finder) struct ProjectFiles {
    pub(in crate::search::ui::file_finder) root: PathBuf,
    /// The files offered first with an empty query.
    pub(in crate::search::ui::file_finder) recent: Vec<PathBuf>,
    /// The files in tabs.
    pub(in crate::search::ui::file_finder) open: HashSet<PathBuf>,
    pub(in crate::search::ui::file_finder) git: Entity<GitStore>,
    pub(in crate::search::ui::file_finder) matcher: PathMatcher,
    /// What an empty query lists under the recent files: the other files by path. `None` — the
    /// walk is still running, and they come in the order they are found.
    pub(in crate::search::ui::file_finder) listing: Option<Vec<Arc<str>>>,
    /// Result of the walk; `None` means the walk is still running.
    pub(in crate::search::ui::file_finder) walk: Option<WalkSummary>,
    /// When the window is closed, the walk stops.
    pub(in crate::search::ui::file_finder) cancel: Arc<AtomicBool>,
    pub(in crate::search::ui::file_finder) _tasks: [Task<()>; 2],
}
