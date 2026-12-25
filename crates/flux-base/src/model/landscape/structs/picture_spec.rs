use crate::model::landscape::{Composition, DayPeriod};
use crate::settings::LandscapeScene;

/// Everything a picture depends on.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PictureSpec {
    pub scene: LandscapeScene,
    pub period: DayPeriod,
    /// The colors for a dark theme.
    pub dark: bool,
    /// The screen's background (`0xRRGGBB`): the picture is opaque and melts into it.
    pub background: u32,
    /// The size on the screen, in points.
    pub size: (f32, f32),
    /// Pixels in a point.
    pub scale: f32,
    pub composition: Composition,
}
