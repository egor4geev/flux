use gpui::{Styled, px};

use crate::components::RADIUS_MD;
use crate::ui::params::Corners;

impl Corners {
    /// A card of one row, or no card at all.
    pub(in crate::ui::params) const ALL: Self = Self {
        top: true,
        bottom: true,
    };

    /// Rounds a background as the card is, inside its border.
    pub(in crate::ui::params) fn round<E: Styled>(self, mut element: E) -> E {
        let radius = px(RADIUS_MD - 1.);
        if self.top {
            element = element.rounded_t(radius);
        }
        if self.bottom {
            element = element.rounded_b(radius);
        }
        element
    }
}
