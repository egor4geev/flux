use crate::model::composer::{FileSearch, Token};

/// The list for the token at the caret.
pub(crate) struct Suggestions {
    pub(crate) token: Token,
    pub(crate) files: Option<FileSearch>,
    pub(crate) selected: usize,
}
