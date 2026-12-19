#[derive(Debug, Clone)]
pub(in crate::editor::model::lsp::store) struct Progress {
    pub(in crate::editor::model::lsp::store) token: String,
    pub(in crate::editor::model::lsp::store) title: Option<String>,
    pub(in crate::editor::model::lsp::store) message: Option<String>,
    pub(in crate::editor::model::lsp::store) percentage: Option<u32>,
}
