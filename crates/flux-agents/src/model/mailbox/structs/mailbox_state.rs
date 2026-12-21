use std::collections::VecDeque;

use crate::model::mailbox::Envelope;

/// Per-session FIFO mailbox queue and loop-protection counters.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MailboxState {
    pub(in crate::model::mailbox) queue: VecDeque<Envelope>,
    pub(in crate::model::mailbox) auto_exchanges: u32,
    pub(in crate::model::mailbox) max_auto_exchanges: u32,
    pub(in crate::model::mailbox) paused_by_stop: bool,
    pub(in crate::model::mailbox) paused_by_limit: bool,
}
