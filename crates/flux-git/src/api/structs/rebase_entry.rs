use crate::RebaseAction;

/// A line of the plan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RebaseEntry {
    pub oid: String,
    pub summary: String,
    pub action: RebaseAction,
    /// Reword: the new message. Squash: the message of the commit the run becomes (`None` — the
    /// messages joined as git does).
    pub message: Option<String>,
}
