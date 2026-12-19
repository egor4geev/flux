//! What the hub of the window's Claude sessions tells the window (`agents::store`).

use std::path::PathBuf;

use gpui::Entity;

use crate::agents::history::SessionPlace;
use crate::agents::session::ClaudeSession;

/// What the hub tells the window.
#[derive(Debug, Clone, PartialEq)]
pub enum ClaudeStoreEvent {
    SessionAdded(Entity<ClaudeSession>),
    SessionRemoved(Entity<ClaudeSession>),
    /// A session asks the user something (the CLI's request id).
    Attention {
        session: Entity<ClaudeSession>,
        request: String,
    },
    /// The question went (answered, withdrawn).
    Resolved {
        session: Entity<ClaudeSession>,
        request: String,
    },
    /// A session finished its work: nothing runs in it any more after a turn.
    Finished {
        session: Entity<ClaudeSession>,
        is_error: bool,
    },
    /// A session's process stopped by itself with an error.
    Failed {
        session: Entity<ClaudeSession>,
        code: Option<i32>,
        stderr: Vec<String>,
    },
    /// Claude changed these files.
    FilesChanged(Vec<PathBuf>),
    /// The CLI's state, the limits, a session's status or title: redraw.
    Changed,
    /// Claude calls a Flux tool: the window runs it ([`crate::agents::tools::call`]) and answers
    /// the session ([`ClaudeSession::answer_tool`]).
    ToolCall {
        session: Entity<ClaudeSession>,
        request: String,
        tool: String,
        input: serde_json::Value,
    },
    /// An edit of Claude ran: the window tells Claude what language servers now find wrong in the
    /// file ([`crate::agents::tools::after_edit`], [`ClaudeSession::answer_edit_hook`]).
    EditHook {
        session: Entity<ClaudeSession>,
        request: String,
        path: PathBuf,
    },
    /// A session open when the project last closed came back (Settings → Claude Code → "Reopen
    /// sessions with the project"): its chat goes back to an editor tab (`active` — the active one)
    /// without coming into sight.
    SessionRestored {
        session: Entity<ClaudeSession>,
        place: SessionPlace,
        active: bool,
    },
}
