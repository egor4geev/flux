use gpui::Task;

/// The sweep of the tabs' trees: one for the application.
pub(in crate::model::highlighter) struct TreeSweep {
    pub(in crate::model::highlighter) _task: Task<()>,
}
