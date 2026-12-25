use std::sync::Arc;
use std::time::Instant;

use gpui::{Entity, RenderImage, Task};

use crate::model::landscape::{DayPeriod, PictureSpec};
use crate::ui::landscape::Flock;

/// The mountains of one screen: the picture on it and the one being prepared. It lives as long as
/// the screen is drawn, and takes the picture along.
pub(in crate::ui::landscape) struct LandscapePicture {
    pub shown: Option<(PictureSpec, Arc<RenderImage>)>,
    /// When the first picture came: it fades in.
    pub shown_at: Option<Instant>,
    /// The picture the last frame needs.
    pub wanted: Option<PictureSpec>,
    /// Prepares a picture; sizes asked for meanwhile wait for it, so a window being resized
    /// doesn't pile up work.
    pub preparing: Option<Task<()>>,
    /// The time of day in the last frame.
    pub period: DayPeriod,
    pub flock: Entity<Flock>,
    /// Looks at the clock once a minute.
    pub _clock: Task<()>,
}
