use crate::model::manifest::LanguageSpec;

impl LanguageSpec {
    /// The language id for language servers.
    pub fn lsp_id(&self) -> &str {
        self.lsp_id.as_deref().unwrap_or(&self.id)
    }
}
