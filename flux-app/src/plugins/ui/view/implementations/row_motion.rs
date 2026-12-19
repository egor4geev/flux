use gpui::prelude::*;

use crate::base::motion::{self, Appear, unfold_style};
use crate::plugins::ui::view::RowMotion;

// --- The state of a tree ---

impl RowMotion {
    /// The row unfolding, or sliding in as it fades in; in place, as it is.
    pub(in crate::plugins::ui::view) fn style<E: Styled>(self, element: E) -> E {
        let element = unfold_style(element, self.unfold);
        match self.slide {
            Some((side, value)) if value != 1. => {
                Appear::slide(side * motion::SLIDE, 0.).style(element, value)
            }
            _ => element,
        }
    }
}
