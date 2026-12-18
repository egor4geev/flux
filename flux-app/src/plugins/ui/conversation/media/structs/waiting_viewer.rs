use gpui::WeakEntity;

use crate::media::image_popup::ImagePopup;

/// The viewer opened on a video not downloaded yet: the message put again with its file plays
/// it there.
pub(in crate::plugins::ui::conversation::media) struct WaitingViewer {
    pub(in crate::plugins::ui::conversation::media) popup: WeakEntity<ImagePopup>,
    pub(in crate::plugins::ui::conversation::media) message: String,
    pub(in crate::plugins::ui::conversation::media) part: usize,
    pub(in crate::plugins::ui::conversation::media) index: usize,
}
