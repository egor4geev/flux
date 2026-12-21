//! Summary of one configured flow for remote status / `/flows`.

/// Summary of one configured flow for remote status / `/flows`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlowInfo {
    pub id: String,
    pub name: String,
    pub description: String,
    pub enabled: bool,
    pub paused: bool,
    pub pause_reason: Option<String>,
    pub active_runs: u32,
    pub pending_approvals: u32,
    pub digest_count: u32,
}
