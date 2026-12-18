use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use gpui::Task;

use crate::search::ui::project_search::FileHit;
#[cfg(doc)]
use crate::search::ui::project_search::NAMED_FILES_EXPANDED;

/// Files by name: the project's files and those whose names look like the query.
#[derive(Default)]
pub(in crate::search::ui::project_search) struct NamedFiles {
    /// Relative to the root, with `/`; `None` until the first walk ends.
    pub(in crate::search::ui::project_search) paths: Option<Arc<Vec<Arc<str>>>>,
    /// The best matches, best first (up to [`NAMED_FILES_EXPANDED`]).
    pub(in crate::search::ui::project_search) hits: Vec<FileHit>,
    /// How many files matched in all.
    pub(in crate::search::ui::project_search) total: usize,
    /// «N more files» was chosen: all the hits are shown.
    pub(in crate::search::ui::project_search) expanded: bool,
    /// Stops the walk in progress.
    pub(in crate::search::ui::project_search) cancel: Arc<AtomicBool>,
    /// The walk and the matching; a new one replaces (cancels) the previous one.
    pub(in crate::search::ui::project_search) _walk: Option<Task<()>>,
    pub(in crate::search::ui::project_search) _matching: Option<Task<()>>,
}
