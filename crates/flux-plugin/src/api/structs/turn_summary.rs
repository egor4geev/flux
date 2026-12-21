//! What a turn did, at its end.

use crate::api::{RemoteContext, TurnFile};

/// What a turn did, at its end.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnSummary {
    /// The turn's number in the session, from 1: `TurnDiff` and the rollback name it.
    pub turn: u32,
    pub files: Vec<TurnFile>,
    /// The turn ended with an error: an API error, a limit, an interrupt.
    pub failed: bool,
    /// The agent's last message of the turn: Markdown.
    pub text: String,
    /// How long it took, in seconds.
    pub seconds: u32,
    /// Context window usage at the end of the turn, when known (API 0.7).
    pub context: Option<RemoteContext>,
}
