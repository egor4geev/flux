//! The decoded pictures Flux holds (the memory report, release 0.9.0 part B): plugins' pictures
//! (FluxGram's avatars, photos and link previews), FluxGram's media playing (video frames,
//! animated stickers), the picture viewer's and the video viewer's tabs, the pictures in agents'
//! transcripts, gpui's cache of interface pictures. Each cache says how many pictures it holds decoded and what their pixels take;
//! a picture also takes a tile in each window's sprite atlas while it is drawn — the report's
//! window graphics count those.
//!
//! Read on the window's thread by [`crate::app::memory_report::app_facts`]: counting only, nothing is
//! decoded or copied.

use std::collections::HashSet;
use std::sync::Arc;

use gpui::{App, EntityId, RenderImage};

use crate::media::image_popup::ImagePopup;
use crate::workspace::Workspace;

/// A cache of decoded pictures.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ImageCache {
    /// Plugins' pictures (`plugins::images`): FluxGram's avatars, photos, stickers' still
    /// pictures, link previews — within their budget.
    PluginPictures,
    /// FluxGram's media playing (`plugins::conversation::media`): the frames of videos, GIFs and
    /// round messages, the frames of animated stickers.
    PluginMedia,
    /// The picture viewer's tabs (`image_view`).
    ImageViewer,
    /// Videos open in tabs (`video_view`).
    VideoViewer,
    /// Pictures in agents' transcripts (`agents::transcript`): screenshots pasted into a message,
    /// pictures a tool read.
    Transcripts,
    /// gpui's own cache of pictures shown by path or bytes (`img`): the Markdown preview's
    /// pictures, logos, the message box's attachments — let go a while after no window draws
    /// them (`gpui::IMAGE_ASSET_IDLE`).
    Interface,
}

/// What one cache holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ImageCacheFacts {
    pub cache: ImageCache,
    /// Pictures held decoded (an animation's frames count as one picture).
    pub images: usize,
    /// What their pixels take.
    pub bytes: u64,
}

/// What one cache holds, counted as its owners are walked: each picture once, however many of
/// its places share it.
#[derive(Default)]
pub(crate) struct Tally {
    seen: HashSet<usize>,
    images: usize,
    bytes: u64,
}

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

/// Every cache that holds a picture now, in the order of [`ImageCache`]. A window being updated
/// (the report asked from inside it) can't be read: its pictures are left out.
pub fn collect(cx: &App) -> Vec<ImageCacheFacts> {
    let mut plugin_pictures = Tally::default();
    let mut plugin_media = Tally::default();
    let mut image_viewer = Tally::default();
    let mut video_viewer = Tally::default();
    let mut transcripts = Tally::default();
    crate::plugins::images::count_images(cx, &mut plugin_pictures);
    let mut conversations: HashSet<EntityId> = HashSet::new();
    for handle in cx.windows() {
        let Some(window) = handle.downcast::<Workspace>() else {
            continue;
        };
        let Ok(workspace) = window.read(cx) else {
            continue;
        };
        for view in workspace.image_views() {
            view.read(cx).count_images(&mut image_viewer);
        }
        if let Some(popup) = workspace.modal_view::<ImagePopup>() {
            popup
                .read(cx)
                .count_images(&mut image_viewer, &mut video_viewer, cx);
        }
        for chat in workspace.claude_chats(cx) {
            for transcript in chat.read(cx).transcripts() {
                transcript.count_images(&mut transcripts);
            }
        }
        for tool in workspace.plugins.read(cx).tool_windows() {
            for conversation in tool.view.read(cx).conversations() {
                if conversations.insert(conversation.entity_id()) {
                    conversation.read(cx).count_images(&mut plugin_media);
                }
            }
        }
    }
    [
        plugin_pictures.facts(ImageCache::PluginPictures),
        plugin_media.facts(ImageCache::PluginMedia),
        image_viewer.facts(ImageCache::ImageViewer),
        video_viewer.facts(ImageCache::VideoViewer),
        transcripts.facts(ImageCache::Transcripts),
        interface_pictures(cx),
    ]
    .into_iter()
    .flatten()
    .collect()
}

/// gpui's image assets (`App::image_asset_memory`).
fn interface_pictures(cx: &App) -> Option<ImageCacheFacts> {
    let memory = cx.image_asset_memory();
    (memory.images > 0).then_some(ImageCacheFacts {
        cache: ImageCache::Interface,
        images: memory.images,
        bytes: memory.bytes,
    })
}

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
    use super::*;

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
