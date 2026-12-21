//! Events broadcast from `flux-app` to instances that called `automation.watch(true)`.

use crate::api::{ApprovalItem, FlowNotice};

/// Events broadcast from `flux-app` to instances that called `automation.watch(true)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AutomationEvent {
    Approval(ApprovalItem),
    ApprovalResolved(String),
    Notice(FlowNotice),
    Changed,
}
