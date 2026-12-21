use crate::model::mailbox::{Envelope, PauseReason};

/// Pure routing decision returned by [`MailboxBook`](crate::model::mailbox::MailboxBook) for the host store.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MailboxAction {
    /// Popped the next envelope to send immediately to the ready live session.
    Deliver(Envelope),
    /// Envelope remains queued while the target session finishes its active turn.
    Queue { queue_len: usize },
    /// Envelope remains queued because automatic delivery is paused.
    QueuePaused {
        queue_len: usize,
        reason: PauseReason,
    },
    /// Envelope is queued; wait for the live session's transcript to load, then pump again.
    LoadThenDeliver { queue_len: usize },
    /// Envelope is queued; quietly resume the unloaded session, then wait for load and pump.
    ResumeThenDeliver { queue_len: usize },
    /// Target session cannot receive messages.
    Unavailable(String),
}
