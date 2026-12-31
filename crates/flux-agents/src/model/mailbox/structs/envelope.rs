use std::time::SystemTime;

use crate::model::mailbox::EnvelopeKind;

/// One inter-agent message stored in a session's FIFO mailbox queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    /// First source chat of foreign text in this letter or batch.
    pub foreign: Option<String>,
    /// Stable CLI session ID of the sending agent.
    pub from_session_id: String,
    /// Human-readable label of the sending agent (title or role).
    pub from_label: String,
    /// Message text payload.
    pub body: String,
    /// The zero-based index of the last message of a turn that ended well. The parent may have read it by itself before the
    /// letter goes: then the letter isn't sent. `None` for tasks, errors and stops.
    pub answer: Option<usize>,
    /// Creation timestamp of this envelope.
    pub created_at: SystemTime,
    /// Semantic role of the message.
    pub kind: EnvelopeKind,
}
