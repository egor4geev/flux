use std::cell::{Cell, RefCell};

use gpui::{Bounds, Pixels, Point};

/// A segmented control's gliding pill (Settings: the interface scale, the extra indent): where its
/// segments were drawn last, relative to the control, so the selected one's pill can glide from one
/// to another — segments may wrap and have widths of their own, so their places are measured, not
/// counted. A segment that moved asks for one more frame, and the pill follows. The control is
/// `relative()`; its children: [`Segments::measure_origin`], [`Segments::pill`], the segments, each
/// with a [`Segments::measure`] child and no backdrop of its own while the pill is there.
#[derive(Default)]
pub struct Segments {
    /// The control's padding box in the window, this frame (measured before its segments).
    pub(in crate::base::ui::components) origin: Cell<Point<Pixels>>,
    /// Each segment's place in the control.
    pub(in crate::base::ui::components) places: RefCell<Vec<Option<Bounds<Pixels>>>>,
}
