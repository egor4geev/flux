use gpui::{SharedString, Task};

pub(in crate::ui::rename) enum State {
    Editing,
    /// The request is in flight; closing the field cancels it.
    Renaming {
        _task: Task<()>,
    },
    Failed(SharedString),
}
