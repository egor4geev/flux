use std::sync::Arc;

use flux_media::video::Frame;
use gpui::RenderImage;

/// A frame of a video on screen.
#[derive(Clone)]
pub(in crate::plugins::ui::conversation::media) enum Shown {
    /// The decoder's buffer (macOS), drawn without a copy.
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Surface(Frame),
    /// The frame's pixels (elsewhere).
    Image(Arc<RenderImage>),
}
