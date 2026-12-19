use gpui::Task;

/// The sweep of the tabs' trees: one for the application.
pub(in crate::editor::model::highlighter) struct TreeSweep {
    pub(in crate::editor::model::highlighter) _task: Task<()>,
}
