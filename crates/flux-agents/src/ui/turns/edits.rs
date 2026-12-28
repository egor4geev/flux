//! Editing and restoring conversation turns.

/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agent_chat;
    pub(super) mod restoration;
}

pub(crate) use implementations::agent_chat::scenario_actions;
pub(crate) use implementations::restoration::changed_since;
use implementations::restoration::file_name;
use implementations::restoration::find_tool;
use implementations::restoration::relative;
pub(crate) use implementations::restoration::to_restore;
pub(crate) use implementations::restoration::{current, guard_root, restore_files};
