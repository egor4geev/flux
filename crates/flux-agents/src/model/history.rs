//! Session placement, console state, history search, timestamps and the three session file formats.
//! The sessions open when the project closed come back when it opens (Settings → Claude Code).

/// Enums, one per file.
mod enums {
    pub(super) mod session_place;
}
/// Structs, one per file.
mod structs {
    pub(super) mod chat_folder;
    pub(super) mod console_state;
    pub(super) mod saved_subagent;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod console_format;
    mod console_state;
    pub(super) mod open_sessions_format;
    mod saved_subagent;
    pub(super) mod search;
    mod session_place;
    pub(super) mod timestamps;
    pub(super) mod titles_format;
}

pub use crate::api::OpenSessions;
pub use enums::session_place::SessionPlace;
pub(crate) use implementations::console_format::{parse_console, serialize_console};
pub(crate) use implementations::open_sessions_format::{key, parse, serialize};
pub(crate) use implementations::search::{haystack, shown_prompt, split_positions};
pub(crate) use implementations::timestamps::{now_seconds, seconds, when};
pub(crate) use implementations::titles_format::{TitlesByAgent, parse_titles, serialize_titles};
pub use structs::chat_folder::ChatFolder;
pub use structs::console_state::ConsoleState;
pub(crate) use structs::saved_subagent::SavedSubagent;
