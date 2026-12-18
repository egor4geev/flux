use std::path::Path;
use std::sync::Arc;

use gpui::{App, Image, ImageFormat, Window};

/// The pictures the API takes.
pub(in crate::agents::ui::composer) fn image_format(path: &Path) -> Option<ImageFormat> {
    let extension = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match extension.as_str() {
        "png" => ImageFormat::Png,
        "jpg" | "jpeg" => ImageFormat::Jpeg,
        "gif" => ImageFormat::Gif,
        "webp" => ImageFormat::Webp,
        _ => return None,
    })
}

pub(in crate::agents::ui::composer) fn is_sendable(format: ImageFormat) -> bool {
    matches!(
        format,
        ImageFormat::Png | ImageFormat::Jpeg | ImageFormat::Gif | ImageFormat::Webp
    )
}

/// The message box's pictures in the picture popup, the `index`th in sight.
pub(in crate::agents::ui::composer) fn preview_images(
    images: &[Arc<Image>],
    index: usize,
    window: &mut Window,
    cx: &mut App,
) {
    let pictures = images
        .iter()
        .enumerate()
        .map(|(index, image)| {
            crate::media::image_popup::conversation_picture(
                index,
                image.format.mime_type(),
                Arc::from(image.bytes.as_slice()),
            )
        })
        .collect();
    crate::media::image_popup::show(pictures, index, window, cx);
}
