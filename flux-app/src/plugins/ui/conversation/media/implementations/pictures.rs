use std::sync::Arc;

use flux_media::fxa::Animation;
use gpui::RenderImage;

/// A frame's pixels as gpui's picture; none — not the animation's size.
pub(in crate::plugins::ui::conversation::media) fn picture(
    animation: &Animation,
    pixels: Vec<u8>,
) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(animation.width(), animation.height(), pixels)?;
    // FXA is BGRA with straight alpha: what gpui's sprites take.
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}
