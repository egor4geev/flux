use gpui::{SharedString, Task};

/// What the form knows of the places the name is in.
pub(in crate::ui::rename) enum Places {
    /// The request is in flight; closing the form cancels it.
    Looking {
        _task: Task<()>,
    },
    /// "5 places in 3 files".
    Found(SharedString),
    Failed(SharedString),
}
