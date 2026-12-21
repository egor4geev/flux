//! A frame from the CLI's stdout: what [`crate::process::Process`] hands its owner.

use serde_json::Value;

use crate::RateLimits;
use crate::protocol::{CliRequest, Lifecycle, Message, StreamEvent, System, TurnResult};

/// A frame from the CLI's stdout.
#[derive(Debug, Clone, PartialEq)]
pub enum Incoming {
    System(System),
    /// An event of the message being generated (`--include-partial-messages`); subagents send
    /// none.
    Stream(StreamEvent),
    /// One finished block of Claude's message (each block comes as its own frame).
    Assistant(Message),
    /// The user's side as the CLI adds it: tool results, interrupt markers, a subagent's prompt,
    /// the compaction summary.
    User(Message),
    /// The end of a turn: exactly one per turn.
    Result(TurnResult),
    /// The subscription's usage windows after an API call.
    RateLimit(RateLimits),
    /// What became of a user message: queued, started, completed, cancelled.
    Lifecycle {
        /// The `uuid` Flux gave the message.
        message: String,
        state: Lifecycle,
    },
    /// A request of the CLI to Flux: answer exactly once ([`control_success`],
    /// [`control_error`]).
    ///
    /// [`control_success`]: crate::protocol::control_success
    /// [`control_error`]: crate::protocol::control_error
    Request {
        id: String,
        request: CliRequest,
    },
    /// The answer to one of Flux's control requests.
    Response {
        id: String,
        result: Result<Value, String>,
    },
    /// The CLI withdraws one of its requests (a permission prompt after an interrupt): close it,
    /// don't answer.
    Cancel {
        id: String,
    },
    KeepAlive,
    /// A frame this version doesn't know: kept for the log.
    Unknown(Value),
}
