//! Session placement, console state, history search, timestamps and the three session file formats.
//! The sessions open when the project closed come back when it opens (Settings → Claude Code).

/// Enums, one per file.
mod enums {
    pub(super) mod session_place;
}
/// Structs, one per file.
mod structs {
    pub(super) mod console_state;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod console_format;
    pub(super) mod open_sessions_format;
    pub(super) mod search;
    mod session_place;
    pub(super) mod timestamps;
    pub(super) mod titles_format;
}

pub(crate) use crate::agents::api::OpenSessions;
pub use enums::session_place::SessionPlace;
pub(in crate::agents) use implementations::console_format::{parse_console, serialize_console};
pub(in crate::agents) use implementations::open_sessions_format::{key, parse, serialize};
pub(in crate::agents) use implementations::search::{haystack, shown_prompt, split_positions};
pub(crate) use implementations::timestamps::{now_seconds, seconds, when};
pub(in crate::agents) use implementations::titles_format::{
    TitlesByAgent, parse_titles, serialize_titles,
};
pub use structs::console_state::ConsoleState;
