//! What happens, for the instances that watch.

use crate::api::{
    AgentRegion, Limits, RemoteImage, RemoteRequest, RemoteSession, RemoteSteps, SystemEvent,
    TurnSummary,
};

/// What happens, for the instances that watch.
#[derive(Debug, Clone, PartialEq)]
pub enum RemoteEvent {
    /// A session appeared or changed: its state, title, mode, activity, request, `unseen`.
    Session(Box<RemoteSession>),
    /// A session left the pult: closed, archived.
    SessionGone(String),
    /// Claude's message as it is written: the whole text so far, about four times a second at
    /// most while it grows; `done` — written to the end. `message` names it within the session.
    Text {
        session: String,
        message: u64,
        text: String,
        done: bool,
    },
    /// Generated output from a non-private session, in display order.
    Images {
        session: String,
        images: Vec<RemoteImage>,
    },
    /// A group of steps grew or ended.
    Steps {
        session: String,
        steps: RemoteSteps,
    },
    /// A question to answer (it is in the session's `request` too).
    Request {
        session: String,
        request: RemoteRequest,
    },
    /// The question went: answered in Flux or by a plugin, or withdrawn by Claude.
    Resolved {
        session: String,
        request: String,
    },
    TurnEnded {
        session: String,
        summary: TurnSummary,
    },
    /// The session's process failed: the error, as the chat shows it.
    Failed {
        session: String,
        error: String,
    },
    Limits(Limits),
    Region(AgentRegion),
    System(SystemEvent),
    /// The user chose the plugin's action at a session in the pult (its `[[agent-actions]]` /
    /// `[[claude-actions]]` id). Only the plugin that declared the action gets it ([`send_to`]).
    ///
    /// [`send_to`]: crate::claude_remote::send_to
    Action {
        session: String,
        action: String,
    },
}
