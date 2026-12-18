use std::sync::Arc;

use flux_media::video::Frame;
use gpui::{App, RenderImage};

use crate::media::image_memory::Tally;
use crate::plugins::ui::conversation::media::{Shown, Video};

impl Video {
    pub(in crate::plugins::ui::conversation::media) fn set_frame(
        &mut self,
        frame: Frame,
        cx: &mut App,
    ) {
        let shown = match frame {
            Frame::Pixels {
                width,
                height,
                bgra,
            } => match image::RgbaImage::from_raw(width, height, bgra) {
                Some(buffer) => {
                    Shown::Image(Arc::new(RenderImage::new([image::Frame::new(buffer)])))
                }
                None => return,
            },
            #[cfg(target_os = "macos")]
            surface @ Frame::Surface(_) => Shown::Surface(surface),
        };
        if let Some(Shown::Image(old)) = self.frame.replace(shown) {
            cx.drop_image(old, None);
        }
    }

    pub(in crate::plugins::ui::conversation::media) fn count_images(&self, tally: &mut Tally) {
        match &self.frame {
            Some(Shown::Image(image)) => tally.image(image),
            Some(Shown::Surface(frame)) => tally.frame(frame.bytes()),
            None => {}
        }
    }

    /// Its picture leaves the atlases.
    pub(in crate::plugins::ui::conversation::media) fn release(self, cx: &mut App) {
        if let Some(Shown::Image(image)) = self.frame {
            cx.drop_image(image, None);
        }
    }
}
