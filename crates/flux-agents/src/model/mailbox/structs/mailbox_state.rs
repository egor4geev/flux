use std::collections::VecDeque;

use crate::model::mailbox::Envelope;

/// Per-session FIFO mailbox queue and explicit Stop state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxState {
    pub(in crate::model::mailbox) queue: VecDeque<Envelope>,
    pub(in crate::model::mailbox) paused_by_stop: bool,
}
