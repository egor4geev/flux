//! The mountains of Native (release 0.10.0) without a window: five places drawn by a seeded
//! generator (the same place is always the same mountains), four times of day by the local clock,
//! the colors of each for a light and a dark theme, and the whole picture as SVG text. What draws
//! it and keeps it is `ui::landscape`.

/// The enums, one per file.
mod enums {
    pub(super) mod day_period;
    pub(super) mod detail_ink;
}
/// The structs, one per file.
mod structs {
    pub(super) mod composition;
    pub(super) mod halo;
    pub(super) mod picture_spec;
    pub(super) mod ridge;
    pub(super) mod ridge_detail;
    pub(super) mod scene_colors;
    pub(super) mod scene_random;
    pub(super) mod terrain;
}
/// The code: the types' methods (named as their files) and the functions.
mod implementations {
    pub(super) mod day_period;
    pub(super) mod picture_svg;
    pub(super) mod ranges;
    pub(super) mod scene_colors;
    pub(super) mod scene_random;
    pub(super) mod terrain;
}

pub use enums::day_period::DayPeriod;
pub use implementations::picture_svg::picture_svg;
pub use structs::composition::Composition;
pub use structs::halo::Halo;
pub use structs::picture_spec::PictureSpec;
pub use structs::scene_colors::SceneColors;

use enums::detail_ink::DetailInk;
use implementations::ranges::{HORIZON, RANGES, VIEW_HEIGHT, VIEW_WIDTH};
use structs::ridge::Ridge;
use structs::ridge_detail::RidgeDetail;
use structs::scene_random::SceneRandom;
use structs::terrain::Terrain;
