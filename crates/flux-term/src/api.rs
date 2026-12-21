//! The crate's vocabulary: the size and options a terminal starts with, the events it reports,
//! and what the UI hands it for scrolling and selection.

/// The enums, one per file.
mod enums {
    pub(super) mod scroll_delta;
    pub(super) mod selection_kind;
    pub(super) mod side;
    pub(super) mod terminal_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod process_info;
    pub(super) mod term_size;
    pub(super) mod terminal_options;
}
/// The defaults of the structs above: one file per type, named as the type's file.
mod implementations {
    mod term_size;
    mod terminal_options;
}

pub use enums::scroll_delta::ScrollDelta;
pub use enums::selection_kind::SelectionKind;
pub use enums::side::Side;
pub use enums::terminal_event::TerminalEvent;
pub use structs::process_info::ProcessInfo;
pub use structs::term_size::TermSize;
pub use structs::terminal_options::TerminalOptions;
