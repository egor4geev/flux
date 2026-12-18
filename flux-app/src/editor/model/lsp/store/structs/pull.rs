use gpui::Task;

/// A file's pulled diagnostics on a server.
#[derive(Default)]
pub(in crate::editor::model::lsp::store) struct Pull {
    /// Of the last report the file's current text had: sent with the next pull, so the server may
    /// answer "unchanged".
    pub(in crate::editor::model::lsp::store) result_id: Option<String>,
    /// The next pull (its delay, then the request); dropping it cancels.
    pub(in crate::editor::model::lsp::store) task: Option<Task<()>>,
}
