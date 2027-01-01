//! A terminal session: the shell on a pseudoterminal, the screen it draws on, and the I/O thread
//! between them.
//!
//! alacritty_terminal's event loop owns the PTY: on its own thread it reads the output, parses it
//! into the [`Term`] (behind a fair mutex shared with us), and writes our input. It reports through
//! [`Listener`], which turns its events into [`TerminalEvent`]s and answers the program's queries
//! (colors, text area size) itself. The UI locks the term only briefly: to take a [`Content`]
//! snapshot, to change the selection or the scroll.
//!
//! [`Term`]: alacritty_terminal::term::Term
//! [`TerminalEvent`]: crate::TerminalEvent
//! [`Content`]: crate::Content

/// The structs, one per file.
mod structs {
    pub(super) mod listener;
    pub(super) mod shared;
    pub(super) mod tapped_pty;
    pub(super) mod terminal_events;
    pub(super) mod terminal_session;
}
/// The code: the methods and trait impls of the types above (named as their files), the
/// alacritty adapters of the crate's api types, and the free functions by purpose.
mod implementations {
    pub(super) mod cell_colors;
    mod display;
    mod ending;
    mod listener;
    pub(super) mod point_conversions;
    mod shared;
    mod side;
    mod tapped_pty;
    mod term_size;
    mod terminal_events;
    mod terminal_session;
}

use implementations::cell_colors::cell_colors;
use implementations::point_conversions::{clamp, grid_point};
use structs::listener::Listener;
use structs::shared::Shared;
use structs::tapped_pty::TappedPty;
pub use structs::terminal_events::TerminalEvents;
pub use structs::terminal_session::Terminal;
