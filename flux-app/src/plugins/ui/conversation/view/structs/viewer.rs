use gpui::WeakEntity;

use crate::media::image_popup::ImagePopup;

/// The picture viewer opened on a picture whose full size isn't there yet (API 0.5): the message
/// put again with it swaps the viewer to it.
pub(in crate::plugins::ui::conversation::view) struct Viewer {
    pub(in crate::plugins::ui::conversation::view) popup: WeakEntity<ImagePopup>,
    pub(in crate::plugins::ui::conversation::view) message: String,
    pub(in crate::plugins::ui::conversation::view) part: usize,
    /// The picture's place among the viewer's pictures.
    pub(in crate::plugins::ui::conversation::view) index: usize,
    /// The viewer shows the picture's `path` (not its preview).
    pub(in crate::plugins::ui::conversation::view) shows_path: bool,
}
