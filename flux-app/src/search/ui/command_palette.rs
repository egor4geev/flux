//! Command palette (cmd-shift-p): all actions available where focus was, by name, and the commands
//! and tool windows of the running plugins.
//!
//! The list is built when the palette opens, before focus moves into the palette's input field:
//! gpui knows which actions are handled along the path from the focused element to the root. Making
//! a choice returns focus to where it was and dispatches the action there.
//!
//! The palette remembers what is chosen in it (part 10.4, [`crate::search::command_usage`]): with an empty
//! query the frequent and recent commands come first, under Recently Used; with a query, they rise
//! among matches of the same quality.

/// The enums, one per file.
mod enums {
    pub(super) mod row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod command;
    pub(super) mod label_parts;
    pub(super) mod palette_picker;
}
/// Methods and trait implementations by type, free functions by purpose.
mod implementations {
    pub(super) mod bindings;
    pub(super) mod key_labels;
    mod label_parts;
    mod palette_picker;
    pub(super) mod row_groups;
    pub(super) mod titles;
}

use enums::row::Row;
pub(crate) use implementations::bindings::{Toggle, init, toggle};
use implementations::key_labels::keys_label;
pub(crate) use implementations::key_labels::{keystroke_label, keystroke_label_for};
use implementations::row_groups::grouped_rows;
use implementations::titles::{
    PLUGIN_NAMESPACE, humanize_action_name, namespace_color, own_title, own_title_for, title_case,
};
use structs::command::Command;
use structs::label_parts::LabelParts;
use structs::palette_picker::CommandPalette;
