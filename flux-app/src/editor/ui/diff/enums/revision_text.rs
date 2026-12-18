use std::sync::Arc;

/// A file at a revision, as a side of a comparison.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::editor::ui::diff) enum RevisionText {
    Text(Arc<str>),
    /// No such file there.
    Missing,
    /// Binary or too large to compare.
    Unreadable,
}
