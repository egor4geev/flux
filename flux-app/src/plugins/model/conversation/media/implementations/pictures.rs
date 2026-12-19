use std::sync::Arc;

use flux_media::fxa::Animation;
use flux_plugin::api::ui::{VideoKind, VideoSpec};
use gpui::RenderImage;

use crate::plugins::model::conversation::view::fit;

/// A round video message's side in the feed…
pub(in crate::plugins) const ROUND_SIDE: f32 = 240.;

/// …and while it plays with sound.
const ROUND_LOUD_SIDE: f32 = 320.;

/// Computes a video’s box before drawing it in the feed.
pub(in crate::plugins) fn video_size(
    spec: &VideoSpec,
    loud: bool,
    width: f32,
    photo_width: f32,
    photo_height: f32,
) -> (f32, f32) {
    match spec.kind {
        VideoKind::Round if loud => (ROUND_LOUD_SIDE, ROUND_LOUD_SIDE),
        VideoKind::Round => (ROUND_SIDE, ROUND_SIDE),
        VideoKind::Video | VideoKind::Gif => fit(
            spec.poster.width,
            spec.poster.height,
            width.min(photo_width),
            photo_height,
        ),
    }
}

/// A frame's pixels as gpui's picture; none — not the animation's size.
pub(in crate::plugins::model::conversation::media) fn picture(
    animation: &Animation,
    pixels: Vec<u8>,
) -> Option<Arc<RenderImage>> {
    let buffer = image::RgbaImage::from_raw(animation.width(), animation.height(), pixels)?;
    // FXA is BGRA with straight alpha: what gpui's sprites take.
    Some(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_plugin::api::ui::{ImageShape, ImageSpec};

    #[test]
    fn only_a_round_video_grows_when_loud() {
        let mut spec = VideoSpec {
            kind: VideoKind::Round,
            poster: ImageSpec {
                path: None,
                full: None,
                preview: None,
                width: 800,
                height: 400,
                shape: ImageShape::Rounded,
                play: false,
                label: None,
                progress: None,
                animation: None,
            },
            path: None,
            duration: 1,
            autoplay: true,
            unheard: false,
        };
        assert_eq!(video_size(&spec, false, 300., 360., 360.), (240., 240.));
        assert_eq!(video_size(&spec, true, 300., 360., 360.), (320., 320.));
        spec.kind = VideoKind::Video;
        assert_eq!(video_size(&spec, true, 300., 360., 360.), (300., 150.));
        spec.kind = VideoKind::Gif;
        assert_eq!(video_size(&spec, false, 500., 360., 120.), (240., 120.));
    }
}
