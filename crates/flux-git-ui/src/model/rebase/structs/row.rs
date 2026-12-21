use flux_git::RebaseAction;

/// A commit of the dialog, as the plan has it, with what the list shows.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Row {
    pub(crate) oid: String,
    pub(crate) summary: String,
    pub(crate) action: RebaseAction,
    /// Reword: the new message; squash: the message of the commit its run becomes (held by the
    /// newest squash of the run).
    pub(crate) message: Option<String>,
    /// The user changed `message` (a squash's joined message isn't redone after that).
    pub(crate) edited: bool,
    /// The commit's whole message, author, time.
    pub(crate) full: String,
    pub(crate) author: String,
    pub(crate) time: i64,
}
