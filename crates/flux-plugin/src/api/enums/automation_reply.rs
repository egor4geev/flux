//! Replies to synchronous read-only `AutomationCall`s (`Status`).

use crate::api::EngineStatus;

/// Replies to synchronous read-only `AutomationCall`s (`Status`).
#[derive(Debug)]
pub enum AutomationReply {
    Status(EngineStatus),
    Failed(String),
}
