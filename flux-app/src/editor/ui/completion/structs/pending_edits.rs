use gpui::Task;

use crate::editor::model::completion::Origin;

/// An accepted item waiting for `completionItem/resolve` to bring its additional edits.
pub(in crate::editor::ui::completion) struct PendingEdits {
    pub(in crate::editor::ui::completion) id: u64,
    pub(in crate::editor::ui::completion) origin: Origin,
    pub(in crate::editor::ui::completion) _task: Task<()>,
}
