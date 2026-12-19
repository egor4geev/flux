//! Message data, mentions, command and file suggestions, model choices and permission modes.

/// Enums, one per file.
mod enums {
    pub(super) mod item;
    pub(super) mod token;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_target;
    pub(super) mod choice;
    pub(super) mod editing;
    pub(super) mod editor_context;
    pub(super) mod file_search;
    pub(super) mod returned;
    pub(super) mod sent;
    pub(super) mod suggestions;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_target;
    mod choice;
    pub(super) mod commands;
    pub(super) mod controls;
    mod editor_context;
    mod file_search;
    pub(super) mod images;
    mod item;
    pub(super) mod labels;
    pub(super) mod mentions;
    mod returned;
    pub(super) mod rows;
    pub(super) mod session_commands;
    mod token;
}

pub(in crate::agents) use enums::item::Item;
pub(in crate::agents) use enums::token::Token;
pub(in crate::agents) use implementations::commands::shell_words;
pub(in crate::agents) use implementations::commands::short_tokens;
pub(in crate::agents) use implementations::controls::char_byte;
pub(crate) use implementations::controls::follow_block;
pub(in crate::agents) use implementations::images::image_format;
pub(in crate::agents) use implementations::images::is_sendable;
pub(in crate::agents) use implementations::labels::effort_label;
pub(crate) use implementations::labels::effort_short;
pub(in crate::agents) use implementations::labels::find_model;
pub(in crate::agents) use implementations::labels::menu_modes;
pub(in crate::agents) use implementations::labels::mode_label;
pub(in crate::agents) use implementations::labels::mode_role;
pub(crate) use implementations::labels::mode_role_label;
pub(crate) use implementations::labels::model_label;
pub(in crate::agents) use implementations::labels::next_mode;
pub(in crate::agents) use implementations::labels::reported_model_name;
pub(in crate::agents) use implementations::mentions::mention_path;
pub(in crate::agents) use implementations::mentions::token_at;
use implementations::rows::{RENAME, RESUME};
pub(in crate::agents) use implementations::rows::{command_rows, file_rows};
pub(in crate::agents) use implementations::session_commands::is_resume;
pub(in crate::agents) use implementations::session_commands::parse_rename;
pub use structs::agent_target::AgentTarget;
pub(in crate::agents) use structs::choice::Choice;
pub(in crate::agents) use structs::editing::Editing;
pub use structs::editor_context::EditorContext;
pub(in crate::agents) use structs::file_search::FileSearch;
pub use structs::returned::Returned;
pub(in crate::agents) use structs::sent::Sent;
pub(in crate::agents) use structs::suggestions::Suggestions;
