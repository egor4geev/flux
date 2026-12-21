//! Rewriting history from the log (part D of stage 6.3): the interactive rebase dialog, as
//! JetBrains' "Rebasing Commits" (the plan from a commit up to HEAD: pick, edit, reword, squash,
//! fixup, drop, the order), and the log's shortcuts built on it — Edit Commit Message…, Fixup…,
//! Squash Into…, Drop Commits.
//!
//! The dialog lists the commits newest first, as the log does (the crate's plan is oldest first).
//! Keys in the list: ↑↓ (⇧ — extend the selection), P / E / R / S / F / D (⌫) — the action of the
//! selected commits, ⌥⇧↑ / ⌥⇧↓ — move them (or drag a row), ⇥ — the message field; ⌘↵ starts,
//! Esc cancels (in the message field — back to the list). Under the list: the selected commit's message — editable for a reword, and for a
//! squash the message of the commit the run becomes (prefilled with the messages joined).
//!
//! Rewriting commits that are already on a remote asks first (it will need a force push). A rebase
//! that stops — on conflicts (the Conflicts dialog, as after a merge) or at an `edit` (a
//! notification with Continue Rebase) — goes on through the operation flows of part 6.2.

/// The structs, one per file.
mod structs {
    pub(super) mod dragged_row;
    pub(super) mod message_dialog;
    pub(super) mod rebase_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod dialog_elements;
    pub(super) mod dragged_row;
    pub(super) mod flows;
    pub(super) mod message_dialog;
    pub(super) mod rebase_dialog;
    pub(super) mod rebase_keys;
    pub(super) mod running;
}

pub use crate::git::model::rebase::Loaded;
pub use implementations::flows::drop_commits;
pub use implementations::flows::edit_message;
pub use implementations::flows::meld;
pub use implementations::flows::open_interactive;
pub use implementations::message_dialog::OnMessage;
pub use implementations::rebase_keys::ConfirmMessage;
pub use implementations::rebase_keys::Dismiss;
pub use implementations::rebase_keys::DismissMessage;
pub use implementations::rebase_keys::Drop;
pub use implementations::rebase_keys::Edit;
pub use implementations::rebase_keys::ExtendNext;
pub use implementations::rebase_keys::ExtendPrevious;
pub use implementations::rebase_keys::Fixup;
pub use implementations::rebase_keys::FocusMessage;
pub use implementations::rebase_keys::MoveDown;
pub use implementations::rebase_keys::MoveUp;
pub use implementations::rebase_keys::Pick;
pub use implementations::rebase_keys::Reword;
pub use implementations::rebase_keys::SelectNext;
pub use implementations::rebase_keys::SelectPrevious;
pub use implementations::rebase_keys::Squash;
pub use implementations::rebase_keys::Start;
pub use implementations::rebase_keys::init;
pub use structs::message_dialog::MessageDialog;
pub use structs::rebase_dialog::RebaseDialog;

use implementations::dialog_elements::action_badge;
use implementations::running::{busy, notify_error, rewrite};
use structs::dragged_row::DraggedRow;
