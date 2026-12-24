//! Message data, mentions, command and file suggestions, model choices and permission modes.

/// Enums, one per file.
mod enums {
    pub(super) mod item;
    pub(super) mod queue_fate;
    pub(super) mod token;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_target;
    pub(super) mod choice;
    pub(super) mod editing;
    pub(super) mod editor_context;
    pub(super) mod file_search;
    pub(super) mod footer_fit;
    pub(super) mod footer_words;
    pub(super) mod queued_message;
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
    mod footer_fit;
    pub(super) mod images;
    mod item;
    pub(super) mod labels;
    pub(super) mod mentions;
    pub(super) mod queue;
    mod returned;
    pub(super) mod rows;
    pub(super) mod session_commands;
    mod token;
}

pub(crate) use enums::item::Item;
pub(crate) use enums::queue_fate::QueueFate;
pub(crate) use enums::token::Token;
pub(crate) use implementations::commands::shell_words;
pub(crate) use implementations::commands::short_tokens;
pub(crate) use implementations::controls::char_byte;
pub(crate) use implementations::controls::follow_block;
pub(crate) use implementations::images::image_format;
pub(crate) use implementations::images::is_sendable;
pub use implementations::labels::effort_short;
pub(crate) use implementations::labels::find_model;
pub(crate) use implementations::labels::menu_modes;
pub(crate) use implementations::labels::mode_detail;
pub(crate) use implementations::labels::mode_label;
pub(crate) use implementations::labels::mode_role;
pub use implementations::labels::mode_role_label;
pub(crate) use implementations::labels::model_family;
pub use implementations::labels::model_label;
pub(crate) use implementations::labels::next_mode;
pub(crate) use implementations::labels::option_name;
pub(crate) use implementations::labels::reported_model_name;
pub(crate) use implementations::mentions::mention_path;
pub(crate) use implementations::mentions::token_at;
pub(crate) use implementations::queue::{queue_fate, queued_messages};
use implementations::rows::{RENAME, RESUME};
pub(crate) use implementations::rows::{command_rows, file_rows};
pub(crate) use implementations::session_commands::is_resume;
pub(crate) use implementations::session_commands::parse_rename;
pub use structs::agent_target::AgentTarget;
pub(crate) use structs::choice::Choice;
pub(crate) use structs::editing::Editing;
pub use structs::editor_context::EditorContext;
pub(crate) use structs::file_search::FileSearch;
pub(crate) use structs::footer_fit::FooterFit;
pub(crate) use structs::footer_words::FooterWords;
pub(crate) use structs::queued_message::QueuedMessage;
pub use structs::returned::Returned;
pub(crate) use structs::sent::Sent;
pub(crate) use structs::suggestions::Suggestions;
