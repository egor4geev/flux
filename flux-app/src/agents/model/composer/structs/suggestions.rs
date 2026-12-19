use crate::agents::model::composer::{FileSearch, Token};

/// The list for the token at the caret.
pub(in crate::agents) struct Suggestions {
    pub(in crate::agents) token: Token,
    pub(in crate::agents) files: Option<FileSearch>,
    pub(in crate::agents) selected: usize,
}
