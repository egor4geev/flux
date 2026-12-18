use crate::agents::ui::composer::{FileSearch, Token};

/// The list for the token at the caret.
pub(in crate::agents::ui::composer) struct Suggestions {
    pub(in crate::agents::ui::composer) token: Token,
    pub(in crate::agents::ui::composer) files: Option<FileSearch>,
    pub(in crate::agents::ui::composer) selected: usize,
}
