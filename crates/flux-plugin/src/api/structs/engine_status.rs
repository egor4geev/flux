//! Snapshot returned by `automation.status()`.

use crate::api::{ApprovalItem, DigestItem, FlowInfo};

/// Snapshot returned by `automation.status()`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineStatus {
    pub kill_switch: bool,
    pub flows: Vec<FlowInfo>,
    pub pending_approvals: Vec<ApprovalItem>,
    pub digest: Vec<DigestItem>,
}
