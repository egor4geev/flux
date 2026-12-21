use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_search::PathMatcher;
use gpui::Task;

/// The project's files for `@`: walked in the background when the list opens, matched by nucleo.
pub(crate) struct FileSearch {
    pub(crate) matcher: PathMatcher,
    pub(crate) cancel: Arc<AtomicBool>,
    pub(crate) _tasks: [Task<()>; 2],
}
