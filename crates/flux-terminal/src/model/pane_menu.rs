//! The menu of a terminal: which commands it has now, and which of them wait.

/// The enums, one per file.
mod enums {
    pub(super) mod pane_command;
}
/// The structs, one per file.
mod structs {
    pub(super) mod pane_state;
}
/// The code: the menu itself.
mod implementations {
    pub(super) mod commands;
}

pub(crate) use enums::pane_command::PaneCommand;
pub(crate) use implementations::commands::commands;
pub(crate) use structs::pane_state::PaneState;
