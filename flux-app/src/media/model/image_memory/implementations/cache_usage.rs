use std::collections::HashSet;

use gpui::{App, EntityId, RenderImage};

use crate::media::api::{ImageCache, ImageCacheFacts};
use crate::media::image_popup::ImagePopup;
use crate::media::model::image_memory::Tally;
use crate::workspace::Workspace;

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
    use std::sync::Arc;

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
