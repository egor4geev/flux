use std::rc::Rc;

use gpui::{Bounds, Hitbox, Pixels};

use crate::editor::model::scrollbar::{Kind, PixelMark, Thumb};

/// What the mouse handlers of a frame need.
pub(in crate::editor::ui::scrollbar) struct Geometry {
    pub(in crate::editor::ui::scrollbar) kind: Kind,
    /// The lane (a field: the strip at the text's right edge).
    pub(in crate::editor::ui::scrollbar) lane: Bounds<Pixels>,
    pub(in crate::editor::ui::scrollbar) lane_hitbox: Hitbox,
    pub(in crate::editor::ui::scrollbar) vertical: Option<Thumb>,
    /// The thumb across: its rectangle's left and width (the lane's or the field's).
    pub(in crate::editor::ui::scrollbar) v_left: f32,
    pub(in crate::editor::ui::scrollbar) v_width: f32,
    /// The bottom strip and its thumb.
    pub(in crate::editor::ui::scrollbar) bottom: Option<(Bounds<Pixels>, Hitbox, Thumb)>,
    pub(in crate::editor::ui::scrollbar) marks: Rc<Vec<PixelMark>>,
    /// One page up or down: the view's height less a line.
    pub(in crate::editor::ui::scrollbar) page: f32,
}
