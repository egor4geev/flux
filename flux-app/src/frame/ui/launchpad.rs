//! The launchpad: the tool strips at the sides of the window's frame. A button opens and closes the
//! window of its tool (an island or an overlay window); the open one is on the accent. Flux's own
//! tools ([`Tool`]) and the plugins' tool windows (stage 8) are one model, [`StripTool`]: a stable
//! id, an icon, a count in the corner. A new tool of Flux is a [`Tool`] variant with its icon, label
//! and action, plus its id in [`TOOLS`](crate::base::settings::TOOLS).
//!
//! Where a button stands is the user's (`panels.tools`,
//! [`ToolLayout`](crate::base::settings::ToolLayout)): at the top or the bottom of either side, or
//! nowhere. It is dragged there, with a marker between the buttons, or sent from its menu (the right
//! button). The place of a button says nothing of the place of its window. "…" lists every tool,
//! those off the strips too; without a button on the left it moves to the right strip, without any
//! to the title bar.
//!
//! Claude's icon is a toggle of its own ([`ToggleClaude`]): the console shows in the left island or,
//! when shown, goes, whatever has the focus; ⌘Esc, which its tooltip shows, goes by the focus
//! (part 10.1, «Пульт Claude»).

/// The enums, one per file.
mod enums {
    pub(super) mod tool;
}
/// The structs, one per file.
mod structs {
    pub(super) mod choice_menu;
    pub(super) mod choice_row;
    pub(super) mod dragged_tool;
    pub(super) mod drop_place;
    pub(super) mod placed_tool;
    pub(super) mod strip_shape;
    pub(super) mod strip_tool;
    pub(super) mod strip_views;
    pub(super) mod strips;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod buttons;
    mod choice_menu;
    mod choice_row;
    mod dragged_tool;
    pub(super) mod menus;
    pub(super) mod placement;
    pub(super) mod strip;
    mod tool;
    pub(super) mod tools;
}

pub(crate) use enums::tool::Tool;
pub(crate) use implementations::buttons::more_button;
use implementations::buttons::tool_button;
use implementations::menus::open_tool_menu;
pub(crate) use implementations::menus::{
    close_open, corner_at, indicator_name, move_tool, open_all_tools, restore_layout, send_tool,
    zone_name,
};
pub(in crate::frame::ui) use implementations::placement::{before, drop_place, zones};
use implementations::placement::{has_buttons, home, pinned_zone, strip_height};
pub(crate) use implementations::strip::{
    RestorePanelLayout, ToggleBoards, ToggleClaude, ToggleCommit, ToggleProblems, ToggleSidebar,
    ToggleTerminal, all_hidden, render,
};
pub(crate) use implementations::tools::placed_tools;
use implementations::tools::{available, tools};
pub(crate) use structs::choice_menu::ChoiceMenu;
pub(crate) use structs::choice_row::{ChoiceRow, Choose};
use structs::dragged_tool::DraggedTool;
pub(crate) use structs::drop_place::DropPlace;
pub(crate) use structs::placed_tool::PlacedTool;
pub(in crate::frame::ui) use structs::strip_shape::StripShape;
use structs::strip_tool::StripTool;
pub(crate) use structs::strip_views::StripViews;
pub(crate) use structs::strips::Strips;
