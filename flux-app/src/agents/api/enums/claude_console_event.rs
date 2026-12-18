//! What the Claude console asks the window to do (`agents::console`).

use gpui::Entity;

use crate::agents::api::SessionRef;
use crate::agents::session::ClaudeSession;

/// What the console asks the window to do: everything that needs the editor's tabs, a dialog or a
/// terminal. What only touches the session or the store (answering a question, approving a plan,
/// archiving an idle saved session) the console does itself.
#[derive(Clone, Debug, PartialEq)]
pub enum ClaudeConsoleEvent {
    /// "+" and the empty state: a new session in a new editor tab (default agent).
    NewSession,
    /// Show the session's chat in its editor tab (opening one; a saved session is resumed) and go
    /// into it: ↵, a double click.
    Open(SessionRef),
    /// The same tab, but the keyboard stays in the console: a click.
    Show(SessionRef),
    /// Rename (F2).
    Rename(SessionRef),
    /// Go on with the session in the terminal CLI.
    OpenInTerminal(SessionRef),
    /// Stop the running turn (the process stays).
    Stop(Entity<ClaudeSession>),
    /// Close: out of "Now" into the history; a live session ends (asked when Claude works), its
    /// tab closes.
    Close(SessionRef),
    /// Move to the archive: a live session is unloaded first (asked when Claude works).
    Archive(SessionRef),
    /// A done session's Review: its changes as the commit window's "Claude · <session>" group.
    Review(Entity<ClaudeSession>),
    /// A done session's Rollback: its changes undone (asked first).
    Rollback(Entity<ClaudeSession>),
    /// Focus goes back to the editor (Esc).
    Dismiss,
}
