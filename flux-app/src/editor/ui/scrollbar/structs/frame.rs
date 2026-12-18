use std::rc::Rc;

use gpui::{Bounds, Hsla, Pixels};

use crate::editor::ui::scrollbar::Geometry;

/// One frame of the scrollbar, laid out.
pub(in crate::editor::ui::scrollbar) struct Frame {
    pub(in crate::editor::ui::scrollbar) geometry: Rc<Geometry>,
    /// The marks' quads: bounds and color.
    pub(in crate::editor::ui::scrollbar) quads: Rc<Vec<(Bounds<Pixels>, Hsla)>>,
    pub(in crate::editor::ui::scrollbar) caret: Option<Bounds<Pixels>>,
    /// How much each thumb shows by the time it scrolled (the mouse over it shows it fully).
    pub(in crate::editor::ui::scrollbar) alpha_v: f32,
    pub(in crate::editor::ui::scrollbar) alpha_h: f32,
}
