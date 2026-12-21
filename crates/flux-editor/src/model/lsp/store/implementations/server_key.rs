use crate::model::lsp::store::ServerKey;

impl ServerKey {
    /// The server configuration name.
    pub fn name(&self) -> &str {
        &self.name
    }
}
