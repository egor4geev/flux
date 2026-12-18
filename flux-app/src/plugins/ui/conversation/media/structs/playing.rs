use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use std::time::Instant;

use flux_media::fxa::Animation;
use gpui::RenderImage;

/// A frame read ahead: its index and pixels (`Err` — it couldn't be read).
pub(in crate::plugins::ui::conversation::media) type NextFrame = Result<(u32, Vec<u8>), ()>;

/// An animation of frames playing (an FXA file).
pub(in crate::plugins::ui::conversation::media) struct Playing {
    /// The file.
    pub(in crate::plugins::ui::conversation::media) path: PathBuf,
    pub(in crate::plugins::ui::conversation::media) animation: Arc<Animation>,
    pub(in crate::plugins::ui::conversation::media) looped: bool,
    /// The frame shown.
    pub(in crate::plugins::ui::conversation::media) image: Option<Arc<RenderImage>>,
    /// When the next frame is due.
    pub(in crate::plugins::ui::conversation::media) due: Instant,
    /// The next frame, read off the window's thread.
    pub(in crate::plugins::ui::conversation::media) next: Arc<Mutex<Option<NextFrame>>>,
    /// Played to its end (not looped): the last frame stays.
    pub(in crate::plugins::ui::conversation::media) done: bool,
    /// Frames advanced at a time: 2 while many play at once ([`CROWD`](crate::plugins::ui::conversation::media::implementations::media_state::CROWD)) — half the frames at the
    /// same speed, half the window's redraws.
    pub(in crate::plugins::ui::conversation::media) stride: u32,
}
