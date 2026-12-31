//! All breakpoints of the project: where they are, what is written in them; on and off, muted, taken
//! away. The list is a view of its own — a tab of the debug panel shows it, too — and
//! [`BreakpointsWindow`] is the popup it opens in by ⇧⌘F8.

mod structs {
    pub(super) mod breakpoints_list;
    pub(super) mod breakpoints_window;
    pub(super) mod open_settings;
}

mod implementations {
    mod breakpoints_list;
    mod breakpoints_window;
    mod drawing;
}

pub(crate) use structs::breakpoints_list::BreakpointsList;
pub(crate) use structs::breakpoints_window::BreakpointsWindow;
use structs::open_settings::OpenSettings;
