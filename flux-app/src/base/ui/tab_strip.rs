//! The motion of a tab strip (2026-10-29), shared by the tabs of the editor area, of the terminal
//! panel and of the Git window (`crate::base::motion`):
//!
//! - the highlight under the active tab glides to the next active one, and to its new width;
//! - tabs whose place changed — a tab before them closed, moved or opened, a title grew or shrank
//!   (a terminal following its process, a "same name" detail, a rename) — glide from where they
//!   were drawn into their new places: the places are measured after layout, each frame (FLIP);
//! - a new tab pops in; a closed one leaves as a ghost where it was — fading, taking no input —
//!   while its neighbours glide over it;
//! - a tab dragged over the strip parts the tabs where it would land, and the marker glides there;
//! - a tab scrolled out of view glides into it when it becomes active;
//! - a dropped tab is simply where it landed: the frame after a drop glides nothing.
//!
//! Places are left edges and widths in the strip's content (scrolling moves nothing). Off
//! (`motion::enabled`), the tabs simply are where they are.

/// The enums, one per file.
mod enums {
    pub(super) mod room;
}
/// The structs, one per file.
mod structs {
    pub(super) mod ghost;
    pub(super) mod glide;
    pub(super) mod place;
    pub(super) mod scroll_glide;
    pub(super) mod slot;
    pub(super) mod state;
    pub(super) mod tab_strip;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod glide;
    pub(super) mod room;
    pub(super) mod slot;
    pub(super) mod state;
    pub(super) mod tab_parts;
    pub(super) mod tab_strip;
}

pub use enums::room::Room;
pub use implementations::tab_parts::close_reveal;
pub use implementations::tab_parts::dot;
pub(crate) use implementations::tab_parts::shorten;
pub use implementations::tab_strip::NextTab;
pub use implementations::tab_strip::PrevTab;
pub use structs::tab_strip::Face;
pub use structs::tab_strip::TabStrip;

use structs::ghost::Ghost;
use structs::glide::Glide;
use structs::place::Place;
use structs::scroll_glide::ScrollGlide;
use structs::slot::Slot;
use structs::state::State;
