//! The areas of tabs (release 0.10.0): up to three columns side by side between the tool islands —
//! left, center, right — each with its own strip and its own tab in sight. The center one is always
//! there; a side area comes with its first tab and goes with its last.
//!
//! All tabs of the window stay in one list ([`Workspace::tabs`]), and each knows its area; an area
//! shows its tabs in the order of that list. [`TabAreas`] keeps what is in sight in each area and
//! which of them has the keyboard: [`Workspace::active`] is that area's tab.

/// The structs, one per file.
mod structs {
    pub(super) mod tab_areas;
}
/// The code: the model of the areas, and the window's side of it.
mod implementations {
    pub(super) mod menu;
    mod tab_areas;
    mod workspace;
}

pub(super) use implementations::menu::area_entries;
pub(super) use structs::tab_areas::TabAreas;

pub(super) use crate::project::state::TabArea;
#[cfg(doc)]
use crate::workspace::Workspace;
