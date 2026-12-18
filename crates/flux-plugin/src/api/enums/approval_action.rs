//! Decision submitted by a remote watcher on an approval card.

/// Decision submitted by a remote watcher on an approval card.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ApprovalAction {
    Approve,
    Edit(String),
    Reject,
}
