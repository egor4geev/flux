#[derive(Debug, Clone)]
pub(in crate::model::lsp::store) struct Progress {
    pub(in crate::model::lsp::store) token: String,
    pub(in crate::model::lsp::store) title: Option<String>,
    pub(in crate::model::lsp::store) message: Option<String>,
    pub(in crate::model::lsp::store) percentage: Option<u32>,
}
