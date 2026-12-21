use std::time::SystemTime;

use crate::model::mailbox::EnvelopeKind;

/// One inter-agent message stored in a session's FIFO mailbox queue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Envelope {
    /// Stable CLI session ID of the sending agent.
    pub from_session_id: String,
    /// Human-readable label of the sending agent (title or role).
    pub from_label: String,
    /// Message text payload.
    pub body: String,
    /// Creation timestamp of this envelope.
    pub created_at: SystemTime,
    /// Semantic role of the message.
    pub kind: EnvelopeKind,
}
