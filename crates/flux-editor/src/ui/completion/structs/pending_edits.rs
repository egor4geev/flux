use gpui::Task;

use crate::model::completion::Origin;

/// An accepted item waiting for `completionItem/resolve` to bring its additional edits.
pub(in crate::ui::completion) struct PendingEdits {
    pub(in crate::ui::completion) id: u64,
    pub(in crate::ui::completion) origin: Origin,
    pub(in crate::ui::completion) _task: Task<()>,
}
