use gpui::SharedString;

/// A commit in a short list: what a push sends, what a rebase moves.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) struct CommitLine {
    /// The short hash; empty — the commit's sign instead.
    pub(crate) short: SharedString,
    pub(crate) summary: SharedString,
    pub(crate) author: Option<SharedString>,
    /// "2 h".
    pub(crate) age: Option<SharedString>,
}
