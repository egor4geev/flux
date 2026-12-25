//! Search in a terminal's output (⌘F): a bar at the top of the pane, like the find bar in a file;
//! the terminal element draws the matches, the current one brighter.
//!
//! The window's find bar actions are reused: ⌘F (`find_bar::Deploy`) and ⌘G / ⇧⌘G handled by the
//! terminal come here instead of the file's find bar (⌘R as well: a terminal has nothing to
//! replace), and the bar has the `FindBar` key context, so ↵, ⇧↵, Esc, and the ⌥⌘C/W/R toggles
//! work as in a file.
//!
//! The newest output is at the bottom, so the search runs upward, as in other terminals: the first
//! match is the nearest one at or above the bottom of the view; ↵ and ⌘G go to the match above,
//! ⇧↵ and ⇧⌘G to the one below; past the oldest match the search wraps around to the newest. While
//! the bar is open, the output is searched again as it arrives, throttled to the cost of a search;
//! the current match keeps its number counted from the top of the scrollback, which new output at
//! the bottom doesn't change.

/// The enums, one per file.
mod enums {
    pub(super) mod counter;
    pub(super) mod mode;
    pub(super) mod status;
}
/// The structs, one per file.
mod structs {
    pub(super) mod search_state;
}
/// The code: the methods of the state (named as its file), the course of a search, and the bar.
mod implementations {
    pub(super) mod search_bar;
    pub(super) mod search_flow;
    mod search_state;
}

use enums::counter::Counter;
use enums::mode::Mode;
use enums::status::Status;
pub(crate) use implementations::search_bar::render_bar;
pub(crate) use implementations::search_flow::{actions, deploy, output_changed};
use implementations::search_flow::{close, step, toggle};
pub(crate) use structs::search_state::SearchState;
