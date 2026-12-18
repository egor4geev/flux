use std::path::PathBuf;

/// A file diff attached to a completed tool call (e.g. ACP `diff` content or Claude's
/// `originalFile` + edit output).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: PathBuf,
    /// Full file text before the edit; `None` when the file was created.
    pub old_text: Option<String>,
    /// Full file text after the edit.
    pub new_text: String,
}
