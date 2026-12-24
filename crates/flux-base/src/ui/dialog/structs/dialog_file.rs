use gpui::{Hsla, SharedString};

/// A file a question is about: a row with its icon, its name and its folder.
#[derive(Debug, Clone, PartialEq)]
pub struct DialogFile {
    /// Relative to the repository, with `/`.
    pub path: SharedString,
    /// What happened to it, at the end of the row: a letter in its color.
    pub mark: Option<(SharedString, Hsla)>,
}
