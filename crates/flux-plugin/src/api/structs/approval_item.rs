//! Pending human approval synced to remote watchers.

/// Pending human approval synced to remote watchers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ApprovalItem {
    pub id: String,
    pub flow_id: String,
    pub flow_name: String,
    pub run_id: String,
    pub title: String,
    pub target: Option<String>,
    pub draft_text: String,
    pub allow_edit: bool,
    pub tainted: bool,
    pub created_at_unix: u64,
    pub expires_at_unix: Option<u64>,
}
