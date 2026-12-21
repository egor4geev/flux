//! What the hub of the window's Claude sessions tells the window (`agents::store`).

use std::path::PathBuf;

use gpui::Entity;

use crate::history::SessionPlace;
use crate::session::AgentSession;

/// What the hub tells the window.
#[derive(Debug, Clone, PartialEq)]
pub enum AgentStoreEvent {
    SessionAdded(Entity<AgentSession>),
    SessionRemoved(Entity<AgentSession>),
    /// A session asks the user something (the CLI's request id).
    Attention {
        session: Entity<AgentSession>,
        request: String,
    },
    /// The question went (answered, withdrawn).
    Resolved {
        session: Entity<AgentSession>,
        request: String,
    },
    /// A session finished its work: nothing runs in it any more after a turn.
    Finished {
        session: Entity<AgentSession>,
        is_error: bool,
    },
    /// A session's process stopped by itself with an error.
    Failed {
        session: Entity<AgentSession>,
        code: Option<i32>,
        stderr: Vec<String>,
    },
    /// Claude changed these files.
    FilesChanged(Vec<PathBuf>),
    /// The CLI's state, the limits, a session's status or title: redraw.
    Changed,
    /// Claude calls a Flux tool: the window runs it and answers
    /// the session ([`AgentSession::answer_tool`]).
    ToolCall {
        session: Entity<AgentSession>,
        request: String,
        tool: String,
        input: serde_json::Value,
    },
    /// An edit of Claude ran: the window tells Claude what language servers now find wrong in the
    /// file ([`AgentSession::answer_edit_hook`]).
    EditHook {
        session: Entity<AgentSession>,
        request: String,
        path: PathBuf,
    },
    /// A session open when the project last closed came back (Settings → Claude Code → "Reopen
    /// sessions with the project"): its chat goes back to an editor tab (`active` — the active one)
    /// without coming into sight.
    SessionRestored {
        session: Entity<AgentSession>,
        place: SessionPlace,
        active: bool,
    },
}
