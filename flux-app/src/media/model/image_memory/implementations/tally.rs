use std::sync::Arc;

use gpui::RenderImage;

use crate::media::api::{ImageCache, ImageCacheFacts};
use crate::media::model::image_memory::{Tally, render_image_bytes};

impl Tally {
    /// A decoded picture: counted once by its address.
    pub(crate) fn image(&mut self, image: &Arc<RenderImage>) {
        if self.seen.insert(Arc::as_ptr(image) as usize) {
            self.images += 1;
            self.bytes += render_image_bytes(image);
        }
    }

    /// A picture held outside a [`RenderImage`]: a video decoder's buffer drawn without a copy.
    pub(crate) fn frame(&mut self, bytes: u64) {
        self.images += 1;
        self.bytes += bytes;
    }

    /// Pixels of a picture counted already: an animation's next frame, read ahead.
    pub(crate) fn pixels(&mut self, bytes: u64) {
        self.bytes += bytes;
    }

    pub(crate) fn facts(&self, cache: ImageCache) -> Option<ImageCacheFacts> {
        (self.images > 0).then_some(ImageCacheFacts {
            cache,
            images: self.images,
            bytes: self.bytes,
        })
    }
}
