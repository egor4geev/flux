//! What changed in a coding-agent session (`agents::session`).

use std::path::PathBuf;

use flux_agent::UserInput;
use serde_json::Value;

/// What changed in the session.
#[derive(Debug, Clone, PartialEq)]
pub enum SessionEvent {
    /// The conversation or the session's state changed: redraw.
    Changed,
    /// Idle, working, waiting for the user: the tab's dot, the launchpad, the status bar.
    Status,
    /// A question for the user arrived (by request id): a card; an edit — maybe a diff tab; a
    /// notification when the chat isn't in sight.
    PendingAdded(String),
    /// The question went (answered here or in a diff tab, withdrawn by the agent).
    PendingRemoved(String),
    /// A turn ended.
    TurnFinished {
        is_error: bool,
    },
    /// Nothing runs any more.
    Idle,
    /// The agent changed these files on disk: open documents reload.
    FilesChanged(Vec<PathBuf>),
    Title,
    Limits,
    /// The backend process ended.
    Exited,
    /// The agent called a Flux MCP tool: the window runs it and answers with
    /// [`AgentSession::answer_tool`] under `request`.
    ///
    /// [`AgentSession::answer_tool`]: crate::session::AgentSession::answer_tool
    ToolCall {
        request: String,
        tool: String,
        input: Value,
    },
    /// An edit ran on this file: the window tells the agent what language servers now find wrong
    /// in it, or nothing ([`AgentSession::answer_edit_hook`] under `request`).
    ///
    /// [`AgentSession::answer_edit_hook`]: crate::session::AgentSession::answer_edit_hook
    EditHook {
        request: String,
        path: PathBuf,
    },
    /// Messages that didn't go because the country check blocked the agent. The chat puts them
    /// back into its field.
    Unsent(Vec<UserInput>),
    /// The agent listed its models or slash commands (its process started, its commands changed):
    /// the store keeps them for the agent's next drafts.
    Catalog,
    /// The human user sent a message directly into this session.
    UserSent,
    /// The running turn was interrupted (`by_user`: human Stop vs parent cancellation).
    Interrupted {
        by_user: bool,
    },
}
