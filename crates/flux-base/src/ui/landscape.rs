//! The landscapes of Native (release 0.10.0): a quiet picture of mountains behind the start page and
//! the screens with nothing on them yet. One component draws it for every surface; the scene, the
//! time of day and the motion are the user's (`landscape` in the settings). It never takes the
//! mouse or the focus, and never stands behind code, messages, a terminal or a tree.
//!
//! The mountains are one picture, prepared in the background for a step of sizes and kept by the
//! screen while it is drawn (`LandscapePicture`): typing over it repaints a ready picture, and
//! once the screen is gone, so is the picture. The birds (`Flock`) are a layer of their own, the
//! only thing here that ever moves.
//!
//! Settings show the scenes and the times of day as small pictures: [`LandscapeCards`] keeps those of a
//! page.

/// The enums, one per file.
mod enums {
    pub(super) mod surface;
}
/// The structs, one per file.
mod structs {
    pub(super) mod flock;
    pub(super) mod landscape_cards;
    pub(super) mod landscape_picture;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod drawing;
    pub(super) mod flock;
    pub(super) mod landscape_cards;
    pub(super) mod landscape_picture;
    pub(super) mod surface;
}

pub use crate::model::landscape::DayPeriod;
pub use enums::surface::Surface;
pub use implementations::drawing::landscape;
pub use implementations::drawing::landscape_sky;
pub use structs::landscape_cards::LandscapeCards;

use structs::flock::Flock;
use structs::landscape_picture::LandscapePicture;
