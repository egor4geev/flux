//! What the Claude console asks the window to do (`agents::console`).

use gpui::Entity;

use crate::api::{LiveRunAction, LiveRunId, SessionRef};
use crate::session::AgentSession;

/// What the console asks the window to do: everything that needs the editor's tabs, a dialog or a
/// terminal. What only touches the session or the store (answering a question, approving a plan,
/// archiving an idle saved session) the console does itself.
#[derive(Clone, Debug, PartialEq)]
pub enum AgentConsoleEvent {
    /// "+" and the empty state: a new session in a new editor tab (default agent).
    NewSession,
    /// Folder context menu: a new session bound to the given folder id.
    NewSessionInFolder(String),
    /// Show the session's chat in its editor tab (opening one; a saved session is resumed) and go
    /// into it: ↵, a double click.
    Open(SessionRef),
    /// The same, to answer the question `request` there: its card is the open one. `write` — in the
    /// user's own words, so the message field has the keyboard.
    OpenQuestion {
        session: Entity<AgentSession>,
        request: String,
        write: bool,
    },
    /// The same tab, but the keyboard stays in the console: a click.
    Show(SessionRef),
    /// Rename (F2).
    Rename(SessionRef),
    /// Go on with the session in the terminal CLI.
    OpenInTerminal(SessionRef),
    /// Stop the running turn (the process stays).
    Stop(Entity<AgentSession>),
    /// Close: out of "Now" into the history; a live session ends (asked when Claude works), its
    /// tab closes.
    Close(SessionRef),
    /// Move to the archive: a live session is unloaded first (asked when Claude works).
    Archive(SessionRef),
    /// A done session's Review: its changes as the commit window's "Claude · `<session>`" group.
    Review(Entity<AgentSession>),
    /// A done session's Rollback: its changes undone (asked first).
    Rollback(Entity<AgentSession>),
    /// A plugin's action at the session: one that doesn't watch the sessions of every agent gets the
    /// session's chat, opened (API 0.12).
    PluginAction {
        session: SessionRef,
        plugin: String,
        action: String,
    },
    /// A button of the strip about what the session's agent runs in the window.
    LiveRun {
        session: Entity<AgentSession>,
        run: LiveRunId,
        action: LiveRunAction,
    },
    /// The header's "Hide": the console goes.
    Hide,
    /// Focus goes back to the editor (Esc).
    Dismiss,
}
