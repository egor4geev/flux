use gpui::RenderImage;

/// What a decoded picture's pixels take: every frame, four bytes a pixel.
pub fn render_image_bytes(image: &RenderImage) -> u64 {
    (0..image.frame_count())
        .map(|frame| {
            let size = image.size(frame);
            u64::from(size.width.0.max(0) as u32) * u64::from(size.height.0.max(0) as u32) * 4
        })
        .sum()
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use super::*;
    use crate::media::api::{ImageCache, ImageCacheFacts};
    use crate::media::model::image_memory::Tally;

    fn picture(width: u32, height: u32) -> Arc<RenderImage> {
        let buffer = image::RgbaImage::new(width, height);
        Arc::new(RenderImage::new([image::Frame::new(buffer)]))
    }

    #[test]
    fn a_picture_counts_its_pixels_and_every_frame() {
        assert_eq!(render_image_bytes(&picture(4, 2)), 32);
        let frames = (0..3).map(|_| image::Frame::new(image::RgbaImage::new(10, 10)));
        let animation = RenderImage::new(frames.collect::<Vec<_>>());
        assert_eq!(render_image_bytes(&animation), 3 * 400);
    }

    #[test]
    fn a_shared_picture_counts_once() {
        let mut tally = Tally::default();
        assert_eq!(
            tally.facts(ImageCache::ImageViewer),
            None,
            "empty: left out"
        );
        let shared = picture(4, 2);
        tally.image(&shared);
        tally.image(&shared.clone());
        tally.image(&picture(4, 2));
        tally.frame(100);
        tally.pixels(10);
        assert_eq!(
            tally.facts(ImageCache::ImageViewer),
            Some(ImageCacheFacts {
                cache: ImageCache::ImageViewer,
                images: 3,
                bytes: 32 + 32 + 100 + 10,
            })
        );
    }
}
