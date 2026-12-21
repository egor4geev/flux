//! How an edit participates in undo history.

/// The kind of an edit: it decides whether the edit is merged with the previous one in the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EditKind {
    Insert,
    Delete,
    /// Never merged: paste from the clipboard, a newline, etc.
    Other,
}
