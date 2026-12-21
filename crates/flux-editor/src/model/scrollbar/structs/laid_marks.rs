use std::rc::Rc;

use gpui::{Bounds, Hsla, Pixels};

use crate::model::scrollbar::PixelMark;

/// The marks of the last frame laid out on the lane: kept while the marks, the lane and the rows
/// stay the same (scrolling and the caret's blinking change none of them).
pub struct LaidMarks {
    pub(crate) key: u64,
    pub(crate) marks: Rc<Vec<PixelMark>>,
    pub(crate) quads: Rc<Vec<(Bounds<Pixels>, Hsla)>>,
}
