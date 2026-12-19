use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_search::PathMatcher;
use gpui::Task;

/// The project's files for `@`: walked in the background when the list opens, matched by nucleo.
pub(in crate::agents) struct FileSearch {
    pub(in crate::agents) matcher: PathMatcher,
    pub(in crate::agents) cancel: Arc<AtomicBool>,
    pub(in crate::agents) _tasks: [Task<()>; 2],
}
