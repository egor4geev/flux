//! What the terminal hands the rest of the window: the events of a terminal, a tab and the panel,
//! where a ⌘-clicked link leads, how a plugin's terminal starts, and a tab being dragged.

/// The enums, one per file.
mod enums {
    pub(super) mod terminal_group_event;
    pub(super) mod terminal_link;
    pub(super) mod terminal_panel_event;
    pub(super) mod terminal_view_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod dragged_terminal;
    pub(super) mod spawn_spec;
}

pub(crate) use enums::terminal_group_event::TerminalGroupEvent;
pub(crate) use enums::terminal_link::TerminalLink;
pub(crate) use enums::terminal_panel_event::TerminalPanelEvent;
pub(crate) use enums::terminal_view_event::TerminalViewEvent;
pub(crate) use structs::dragged_terminal::DraggedTerminal;
pub(crate) use structs::spawn_spec::SpawnSpec;
