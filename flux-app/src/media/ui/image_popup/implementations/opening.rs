use std::sync::Arc;

use gpui::{App, Entity, Window};

use crate::media::api::MediaItem;
use crate::media::image_view::ImageSource;
use crate::media::ui::image_popup::{ImagePopup, ViewerHost};

/// Registers the window callbacks that open the media viewer popup and promote a picture to a tab.
pub fn set_host(host: ViewerHost, cx: &mut App) {
    cx.set_global(host);
}

/// A picture of the conversation as the popup and the image tab take it: "image-2.png" for the
/// `index`th of its message (from 0), its media type ("image/png") and its bytes.
pub fn conversation_picture(index: usize, media_type: &str, data: Arc<[u8]>) -> ImageSource {
    let extension = match media_type {
        "image/jpeg" | "image/jpg" => "jpg",
        "image/gif" => "gif",
        "image/webp" => "webp",
        _ => "png",
    };
    ImageSource::Bytes {
        name: format!("image-{}.{extension}", index + 1),
        media_type: media_type.to_string(),
        data,
    }
}

/// Opens the popup over the window with `pictures`, the `index`th in sight.
pub fn show(pictures: Vec<ImageSource>, index: usize, window: &mut Window, cx: &mut App) {
    let Some(handler) = cx.try_global::<ViewerHost>().map(|host| host.show_pictures) else {
        return;
    };
    handler(pictures, index, window, cx);
}

/// The media viewer over the window with pictures and videos, the `index`th in sight: a plugin's
/// conversation, a gallery. The popup, to tell it of a video's file when it comes.
pub fn show_media(
    items: Vec<MediaItem>,
    index: usize,
    window: &mut Window,
    cx: &mut App,
) -> Option<Entity<ImagePopup>> {
    let handler = cx.try_global::<ViewerHost>().map(|host| host.show_media)?;
    handler(items, index, window, cx)
}

/// Opens the picture in sight in an image tab and dismisses the viewer popup.
pub(in crate::media::ui::image_popup) fn open_in_tab(
    source: ImageSource,
    window: &mut Window,
    cx: &mut App,
) {
    let Some(handler) = cx.try_global::<ViewerHost>().map(|host| host.open_in_tab) else {
        return;
    };
    handler(source, window, cx);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn conversation_pictures_are_named_by_their_place_and_type() {
        let data: Arc<[u8]> = Arc::from(&[1u8, 2, 3][..]);
        let ImageSource::Bytes {
            name, media_type, ..
        } = conversation_picture(1, "image/jpeg", data.clone())
        else {
            panic!("bytes");
        };
        assert_eq!(
            (name.as_str(), media_type.as_str()),
            ("image-2.jpg", "image/jpeg")
        );
        let ImageSource::Bytes { name, .. } = conversation_picture(0, "image/png", data) else {
            panic!("bytes");
        };
        assert_eq!(name, "image-1.png");
    }
}
