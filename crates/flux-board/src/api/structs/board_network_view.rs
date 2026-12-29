use crate::api::{NetworkGrantSummary, NetworkIssue, PendingNetworkRequest};

/// Host-owned snapshot of a mounted board's network state, rendered inside the board UI.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BoardNetworkView {
    pub board_id: Option<String>,
    pub pending: Option<PendingNetworkRequest>,
    pub in_flight: bool,
    pub grants: Vec<NetworkGrantSummary>,
    pub last_issue: Option<NetworkIssue>,
    pub panel_open: bool,
}
