use std::sync::Arc;

use gpui::{App, Image, Window};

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
