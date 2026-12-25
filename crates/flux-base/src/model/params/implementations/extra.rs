use gpui::SharedString;

use crate::model::params::{Extra, Query};

impl Extra {
    pub fn new(id: impl Into<SharedString>, label: impl Into<SharedString>) -> Self {
        Self {
            id: id.into(),
            label: label.into(),
            hint: SharedString::default(),
            words: SharedString::default(),
        }
    }

    /// What it is, in a sentence.
    pub fn hint(mut self, hint: impl Into<SharedString>) -> Self {
        self.hint = hint.into();
        self
    }

    /// More words the search finds it by.
    pub fn words(mut self, words: impl Into<SharedString>) -> Self {
        self.words = words.into();
        self
    }

    /// How well it answers the query ([`Query::score`]); `path` — the page's.
    pub fn score(&self, query: &Query, path: &str) -> u8 {
        query.score(&self.label, &self.hint, &[path, &self.words])
    }
}
