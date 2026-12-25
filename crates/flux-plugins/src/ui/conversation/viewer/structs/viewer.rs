use gpui::WeakEntity;

use crate::media::image_popup::ImagePopup;

/// The picture viewer opened on a picture whose full size isn't there yet (API 0.5): the message
/// put again with it swaps the viewer to it.
pub(in crate::ui::conversation) struct Viewer {
    pub(in crate::ui::conversation) popup: WeakEntity<ImagePopup>,
    pub(in crate::ui::conversation) message: String,
    pub(in crate::ui::conversation) part: usize,
    /// The picture's place among the viewer's pictures.
    pub(in crate::ui::conversation) index: usize,
    /// The viewer shows the picture's `path` (not its preview).
    pub(in crate::ui::conversation) shows_path: bool,
}
