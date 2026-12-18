use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_search::PathMatcher;
use gpui::Task;

/// The project's files for `@`: walked in the background when the list opens, matched by nucleo.
pub(in crate::agents::ui::composer) struct FileSearch {
    pub(in crate::agents::ui::composer) matcher: PathMatcher,
    pub(in crate::agents::ui::composer) cancel: Arc<AtomicBool>,
    pub(in crate::agents::ui::composer) _tasks: [Task<()>; 2],
}
