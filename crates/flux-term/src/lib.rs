//! Terminal emulation without UI.
//!
//! A [`Terminal`] runs the user's shell on a pseudoterminal and keeps its screen: alacritty_terminal
//! parses the output on a background thread into a grid with scrollback. The UI draws a [`Content`]
//! snapshot of the visible rows and sends input bytes back; events (new output, title, bell, exit)
//! come out as a `futures` stream, so any executor (gpui in flux-app) can await them.
//!
//! Pure helpers for the UI: [`keys`] turns keystrokes into the bytes a terminal program expects,
//! [`mouse`] encodes mouse reports, [`links`] finds URLs and file locations in a line of output.
//! A [`Transcript`] keeps what a program printed as plain text.

/// Contracts: the types the UI hands a terminal and gets back from it.
mod api;
/// Data and decisions without I/O: the screen snapshot, keys, mouse reports, links, search, the plain
/// text of the output.
mod model {
    pub mod content;
    pub mod keys;
    pub mod links;
    pub mod mouse;
    pub(crate) mod search;
    pub(crate) mod transcript;
}
/// The outside world: the PTY and its I/O thread, processes, the shell, paths on disk.
mod services {
    pub mod paths;
    pub(crate) mod process;
    pub(crate) mod shell;
    pub(crate) mod terminal;
}

pub use api::{
    ProcessInfo, ScrollDelta, SelectionKind, Side, TermSize, TerminalEvent, TerminalOptions,
};
pub use model::content::{
    CellFlags, Content, Cursor, CursorShape, GridPoint, MouseMode, Palette, RenderCell, Rgb,
    SelectionBounds, TermMode, Underline,
};
pub use model::links::{Link, LinkTarget};
pub use model::search::{SearchError, SearchMatch, SearchOptions, SearchResults};
pub use model::transcript::Transcript;
pub use model::{content, keys, links, mouse};
pub use services::paths;
pub use services::shell::login_shell;
pub use services::terminal::{Terminal, TerminalEvents};
