use crate::model::mailbox::PauseReason;

/// Outcome reported when enqueueing a message into a target session's mailbox.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum EnqueueOutcome {
    /// Delivered immediately to an idle live session.
    DeliveredNow,
    /// Placed in the FIFO queue and scheduled for delivery once the session is ready.
    Queued { queue_len: usize },
    /// Placed in the FIFO queue, but automatic delivery is paused until user action.
    QueuedPaused {
        queue_len: usize,
        reason: PauseReason,
    },
    /// Target session cannot accept messages (deleted, archived, unknown, or agent unavailable).
    TargetUnavailable { reason: String },
}
