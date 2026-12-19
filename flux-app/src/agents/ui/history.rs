//! The project's Claude sessions (part 9.2): "Resume Session…" — `/resume` in the message field,
//! the palette — lists the saved sessions of the project
//! (`~/.claude/projects`, the terminal's and Flux's alike) in a popup; the chosen one comes back in
//! a tab, its conversation read from the transcript, and goes on with `claude --resume`.
//!
//! - The popup ([`open`], [`open_at`]): a [`Picker`](crate::base::picker::Picker) — a search over the titles and the first
//!   prompts, rows with the time of the last activity and the branch; the sessions open in this
//!   window are marked, choosing one of them brings its chat into sight where it is. A session is
//!   deleted with the trash on its row or ⌘⌫ (part 10.2): after a question, its transcript and its
//!   folder (subagents, tool results) go to the Trash; an open one is closed first.
//!
//! [`open`]: crate::agents::ui::history::open
//! [`open_at`]: crate::agents::ui::history::open_at

/// Structs, one per file.
mod structs {
    pub(super) mod history_delegate;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod history_delegate;
    pub(super) mod popup;
    pub(super) mod rows;
}

use implementations::popup::RESELECT;
pub use implementations::popup::*;
use implementations::rows::branch_chip;
use structs::history_delegate::HistoryDelegate;
