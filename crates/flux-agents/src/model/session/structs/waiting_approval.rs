use futures::channel::oneshot;

use crate::api::{ApprovalRefusal, ToolApproval};

/// A tool of Flux that waits for the user's word.
pub(in crate::model::session) struct WaitingApproval {
    pub(in crate::model::session) request: String,
    pub(in crate::model::session) approval: ToolApproval,
    pub(in crate::model::session) answer: oneshot::Sender<Result<(), ApprovalRefusal>>,
}
