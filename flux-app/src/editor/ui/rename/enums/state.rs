use gpui::{SharedString, Task};

pub(in crate::editor::ui::rename) enum State {
    Editing,
    /// The request is in flight; closing the field cancels it.
    Renaming {
        _task: Task<()>,
    },
    Failed(SharedString),
}
