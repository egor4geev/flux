//! The project's Claude sessions (part 9.2): "Resume Session…" — `/resume` in the message field,
//! the palette — lists the saved sessions of the project
//! (`~/.claude/projects`, the terminal's and Flux's alike) in a popup; the chosen one comes back in
//! a tab, its conversation read from the transcript, and goes on with `claude --resume`. The
//! sessions open when the project closed come back when it opens (Settings → Claude Code).
//!
//! - The popup ([`open`], [`open_at`]): a [`Picker`](crate::base::picker::Picker) — a search over the titles and the first
//!   prompts, rows with the time of the last activity and the branch; the sessions open in this
//!   window are marked, choosing one of them brings its chat into sight where it is. A session is
//!   deleted with the trash on its row or ⌘⌫ (part 10.2): after a question, its transcript and its
//!   folder (subagents, tool results) go to the Trash; an open one is closed first.
//! - The open sessions of a project ([`OpenSessions`]: the chats in the editor's tabs) are kept in `~/Library/Application Support/flux/claude-sessions.json`
//!   (`FLUX_CLAUDE_SESSIONS_FILE`; in scenarios without it — neither read nor written), written
//!   whenever they change ([`crate::agents::ClaudeStore::persist`]).

/// Enums, one per file.
mod enums {
    pub(super) mod session_place;
}
/// Structs, one per file.
mod structs {
    pub(super) mod console_state;
    pub(super) mod history_delegate;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod console_files;
    mod history_delegate;
    pub(super) mod popup;
    pub(super) mod search;
    pub(super) mod session_files;
    mod session_place;
    pub(super) mod timestamps;
    pub(super) mod titles;
}

pub(crate) use crate::agents::api::OpenSessions;
pub use enums::session_place::SessionPlace;
pub use implementations::console_files::load_console;
pub use implementations::console_files::save_console;
use implementations::console_files::write;
use implementations::popup::RESELECT;
pub use implementations::popup::*;
use implementations::search::branch_chip;
use implementations::search::haystack;
pub(crate) use implementations::search::shown_prompt;
use implementations::search::split_positions;
use implementations::session_files::console_path;
#[cfg(test)]
use implementations::session_files::file_path_for;
use implementations::session_files::key;
pub(crate) use implementations::session_files::legacy_plugin_steps_path;
pub use implementations::session_files::load_open;
pub(crate) use implementations::session_files::plugin_steps_path;
use implementations::session_files::read_with_legacy;
pub use implementations::session_files::save_open;
use implementations::session_files::titles_path;
pub(crate) use implementations::timestamps::now_seconds;
pub(crate) use implementations::timestamps::seconds;
pub(crate) use implementations::timestamps::when;
pub use implementations::titles::apply_custom_titles;
pub use implementations::titles::forget_session_title;
pub use implementations::titles::load_session_title;
pub use implementations::titles::save_session_title;
pub use structs::console_state::ConsoleState;
use structs::history_delegate::HistoryDelegate;
