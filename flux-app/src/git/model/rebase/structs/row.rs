use flux_git::RebaseAction;

/// A commit of the dialog, as the plan has it, with what the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in crate::git) struct Row {
    pub(in crate::git) oid: String,
    pub(in crate::git) summary: String,
    pub(in crate::git) action: RebaseAction,
    /// Reword: the new message; squash: the message of the commit its run becomes (held by the
    /// newest squash of the run).
    pub(in crate::git) message: Option<String>,
    /// The user changed `message` (a squash's joined message isn't redone after that).
    pub(in crate::git) edited: bool,
    /// The commit's whole message, author, time.
    pub(in crate::git) full: String,
    pub(in crate::git) author: String,
    pub(in crate::git) time: i64,
}
