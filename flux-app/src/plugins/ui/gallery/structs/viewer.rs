use gpui::{Subscription, WeakEntity};

use crate::media::image_popup::ImagePopup;
use crate::plugins::ui::gallery::Shows;

/// The media viewer a click opened: the gallery's item at each of its places, and what it shows
/// of each.
pub(in crate::plugins::ui::gallery) struct Viewer {
    pub(in crate::plugins::ui::gallery) popup: WeakEntity<ImagePopup>,
    pub(in crate::plugins::ui::gallery) items: Vec<(String, Shows)>,
    pub(in crate::plugins::ui::gallery) _shown: Subscription,
}
