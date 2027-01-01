//! The window's own surfaces around the islands: its title, the title bar, the status bar with the
//! bell. What the narrow window leaves out is decided apart from the drawing
//! ([`HeaderFit`](crate::frame::title_bar::HeaderFit), [`has_room`]).

/// The structs, one per file.
mod structs {
    pub(super) mod limits_popover;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod agent_items;
    mod bell;
    mod debug_item;
    pub(super) mod limits_popover;
    pub(super) mod membership_item;
    pub(super) mod status_bar;
    pub(super) mod status_fit;
    mod title;
    mod title_bar;
}

use implementations::agent_items::status_item;
use implementations::limits_popover::level_color;
use implementations::membership_item::membership_in_status_bar;
use implementations::status_bar::opens_popup;
use implementations::status_fit::{LEFT, RIGHT, has_room};
use structs::limits_popover::LimitsPopover;
