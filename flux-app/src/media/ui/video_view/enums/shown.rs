use std::sync::Arc;

use flux_media::video::Frame;
use gpui::RenderImage;

/// A frame on screen.
pub(in crate::media::ui::video_view) enum Shown {
    #[cfg_attr(not(target_os = "macos"), allow(dead_code))]
    Surface(Frame),
    Image(Arc<RenderImage>),
}
