use std::sync::Arc;

/// A file at a revision, as a side of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RevisionText {
    Text(Arc<str>),
    /// No such file there.
    Missing,
    /// Binary or too large to compare.
    Unreadable,
}
