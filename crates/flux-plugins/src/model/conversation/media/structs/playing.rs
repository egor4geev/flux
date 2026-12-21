use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use flux_media::fxa::Animation;
use gpui::RenderImage;

/// A frame read ahead: its index and pixels (`Err` — it couldn't be read).
pub(crate) type NextFrame = Result<(u32, Vec<u8>), ()>;

/// An animation of frames playing (an FXA file).
pub(crate) struct Playing {
    /// The file.
    pub(crate) path: PathBuf,
    pub(in crate::model::conversation::media) animation: Arc<Animation>,
    pub(in crate::model::conversation::media) looped: bool,
    /// The frame shown.
    pub(crate) image: Option<Arc<RenderImage>>,
    /// When the next frame is due.
    pub(in crate::model::conversation::media) due: Instant,
    /// The next frame, read off the window's thread.
    pub(crate) next: Arc<Mutex<Option<NextFrame>>>,
    /// Played to its end (not looped): the last frame stays.
    pub(crate) done: bool,
    /// Frames advanced at a time: 2 while many play at once ([`CROWD`](crate::model::conversation::media::implementations::playing::CROWD)) — half the frames at the
    /// same speed, half the window's redraws.
    pub(crate) stride: u32,
}
