use crate::model::manifest::ClaudeToolSpec;

impl ClaudeToolSpec {
    /// Fail-closed foreign-text classification: plugin read tools taint automation runs unless
    /// explicitly declared `foreign-text = false`.
    pub fn is_foreign_text(&self) -> bool {
        self.foreign_text.unwrap_or(!self.write)
    }
}
