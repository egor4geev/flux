use gpui::{Pixels, Point, point, px};

use crate::ui::composer::OpenMenu;
use flux_base::popup;

impl OpenMenu {
    /// The menu's bottom-left corner: above the chip it opened from.
    pub(in crate::ui::composer) fn corner(&self) -> Point<Pixels> {
        point(self.anchor.left(), self.anchor.top() - px(popup::POPUP_GAP))
    }
}
