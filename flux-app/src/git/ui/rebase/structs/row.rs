use flux_git::RebaseAction;

/// A commit of the dialog, as the plan has it, with what the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git::ui::rebase) struct Row {
    pub(in crate::git::ui::rebase) oid: String,
    pub(in crate::git::ui::rebase) summary: String,
    pub(in crate::git::ui::rebase) action: RebaseAction,
    /// Reword: the new message; squash: the message of the commit its run becomes (held by the
    /// newest squash of the run).
    pub(in crate::git::ui::rebase) message: Option<String>,
    /// The user changed `message` (a squash's joined message isn't redone after that).
    pub(in crate::git::ui::rebase) edited: bool,
    /// The commit's whole message, author, time.
    pub(in crate::git::ui::rebase) full: String,
    pub(in crate::git::ui::rebase) author: String,
    pub(in crate::git::ui::rebase) time: i64,
}
