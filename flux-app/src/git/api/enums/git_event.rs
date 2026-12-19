//! What the store tells those who watch it.

use gpui::SharedString;

use crate::base::notifications::Notification;

/// What changed, for those who watch the store.
#[derive(Debug, Clone)]
pub enum GitEvent {
    /// A hint for the status bar about the action at hand ("Enter a commit message"); what
    /// happened goes to [`GitEvent::Notify`].
    Message(SharedString),
    /// A notification in the corner of the window (an operation's result, with actions).
    Notify(Notification),
    /// An operation of the store changed files of a repository's working tree (checkout, merge,
    /// stash…): open documents take the new content, those whose files are gone close.
    WorkTreeChanged(usize),
}
