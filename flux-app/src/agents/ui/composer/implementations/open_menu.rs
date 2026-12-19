use gpui::{Pixels, Point, point, px};

use crate::agents::ui::composer::OpenMenu;
use crate::base::popup;

impl OpenMenu {
    /// The menu's bottom-left corner: above the chip it opened from.
    pub(in crate::agents::ui::composer) fn corner(&self) -> Point<Pixels> {
        point(self.anchor.left(), self.anchor.top() - px(popup::POPUP_GAP))
    }
}
