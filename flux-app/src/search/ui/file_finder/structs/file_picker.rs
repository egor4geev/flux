use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_search::{PathMatcher, WalkSummary};
use gpui::{Task, WeakEntity};

use crate::search::model::file_finder::FileQuery;
use crate::search::ui::file_finder::ProjectFiles;
use crate::workspace::Workspace;

pub struct FileFinder {
    pub(in crate::search::ui::file_finder) project: ProjectFiles,
    pub(in crate::search::ui::file_finder) workspace: WeakEntity<Workspace>,
    pub(in crate::search::ui::file_finder) query: FileQuery,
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
