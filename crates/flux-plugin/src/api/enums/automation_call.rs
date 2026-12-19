//! Calls from `automation` WIT interface to `flux-app`.

use crate::api::{ApprovalAction, EmittedTrigger};

/// Calls from `automation` WIT interface to `flux-app`.
#[derive(Debug)]
pub enum AutomationCall {
    Emit(Box<EmittedTrigger>),
    Watch(bool),
    Status,
    SetFlowEnabled {
        flow_id: String,
        enabled: bool,
    },
    SetKillSwitch(bool),
    ResolveApproval {
        approval_id: String,
        action: ApprovalAction,
    },
    ProcessDigest(String),
    DismissDigest(String),
}
