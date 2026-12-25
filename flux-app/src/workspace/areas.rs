//! The areas of tabs (release 0.10.0): up to three columns side by side between the tool islands —
//! left, center, right — each with its own strip and its own tab in sight. The center one is always
//! there; a side area comes with its first tab and goes with its last. A window too narrow for the
//! side areas folds them: their tabs show in the center's strip and go back once there is room.
//!
//! All tabs of the window stay in one list ([`Workspace::tabs`]), and each knows its area; an area
//! shows its tabs in the order of that list. [`TabAreas`] keeps what is in sight in each area and
//! which of them has the keyboard: [`Workspace::active`] is that area's tab.

/// The enums, one per file.
mod enums {
    pub(super) mod drop_zone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod area_strip;
    pub(super) mod area_views;
    pub(super) mod dragged_area_edge;
    pub(super) mod dragged_tab;
    pub(super) mod tab_areas;
    pub(super) mod tab_drop;
}
/// The code: the model of the areas (what is in sight, the widths, where a tab lands), and the
/// window's side of it — the columns, the commands and their keys, dragging tabs.
mod implementations {
    mod area_views;
    mod closing;
    pub(super) mod columns;
    pub(super) mod commands;
    pub(super) mod diffs;
    mod dragged_tab;
    mod dragging;
    pub(super) mod drop_target;
    mod layout;
    pub(super) mod menu;
    pub(super) mod tab_areas;
    mod workspace;
}

pub(super) use enums::drop_zone::DropZone;
pub(super) use implementations::commands::{
    CloseAllTabs, CloseOtherTabs, ShowInProjectTree, TogglePathToFile, area_actions, bind_keys,
};
pub(super) use implementations::diffs::read_working_copy;
pub(super) use implementations::menu::{area_entries, closing_entries, placing_entries};
pub(super) use structs::area_strip::AreaStrip;
pub(super) use structs::area_views::AreaViews;
use structs::dragged_area_edge::DraggedAreaEdge;
pub(super) use structs::dragged_tab::DraggedTab;
pub(super) use structs::tab_areas::TabAreas;
pub(super) use structs::tab_drop::TabDrop;

pub(super) use crate::project::state::TabArea;
#[cfg(doc)]
use crate::workspace::Workspace;
