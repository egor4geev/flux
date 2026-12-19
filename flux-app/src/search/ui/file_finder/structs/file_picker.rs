use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_search::{PathMatcher, WalkSummary};
use gpui::{Task, WeakEntity};

use crate::workspace::Workspace;

pub struct FileFinder {
    pub(in crate::search::ui::file_finder) root: PathBuf,
    pub(in crate::search::ui::file_finder) workspace: WeakEntity<Workspace>,
    pub(in crate::search::ui::file_finder) matcher: PathMatcher,
    /// Result of the walk; `None` means the walk is still running.
    pub(in crate::search::ui::file_finder) walk: Option<WalkSummary>,
    /// When the window is closed, the walk stops.
    pub(in crate::search::ui::file_finder) cancel: Arc<AtomicBool>,
    pub(in crate::search::ui::file_finder) _tasks: [Task<()>; 2],
}
