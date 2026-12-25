use std::collections::HashSet;

use gpui::{App, EntityId};

use crate::media::api::{ImageCache, ImageCacheFacts};
use crate::media::image_memory::Tally;
use crate::media::image_popup::ImagePopup;
use crate::workspace::Workspace;

/// Every cache that holds a picture now, in the order of [`ImageCache`]. A window being updated
/// (the report asked from inside it) can't be read: its pictures are left out.
pub(in crate::app::services::memory_report::report) fn collect(cx: &App) -> Vec<ImageCacheFacts> {
    let mut plugin_pictures = Tally::default();
    let mut plugin_media = Tally::default();
    let mut image_viewer = Tally::default();
    let mut video_viewer = Tally::default();
    let mut transcripts = Tally::default();
    crate::media::pictures::count_images(cx, &mut plugin_pictures);
    let mut conversations: HashSet<EntityId> = HashSet::new();
    for handle in cx.windows() {
        let Some(window) = handle.downcast::<Workspace>() else {
            continue;
        };
        let Ok(workspace) = window.read(cx) else {
            continue;
        };
        for view in workspace.image_views(cx) {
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
