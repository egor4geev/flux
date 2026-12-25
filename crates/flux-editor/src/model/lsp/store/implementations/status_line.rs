use crate::model::lsp::store::{StatusLine, Tone};

impl StatusLine {
    /// In the interface language, on one line.
    pub fn text(&self) -> &str {
        &self.text
    }

    pub fn tone(&self) -> Tone {
        self.tone
    }
}
