use std::rc::Rc;

use gpui::{Bounds, Hsla, Pixels};

use crate::editor::model::scrollbar::PixelMark;

/// The marks of the last frame laid out on the lane: kept while the marks, the lane and the rows
/// stay the same (scrolling and the caret's blinking change none of them).
pub(in crate::editor) struct LaidMarks {
    pub(in crate::editor) key: u64,
    pub(in crate::editor) marks: Rc<Vec<PixelMark>>,
    pub(in crate::editor) quads: Rc<Vec<(Bounds<Pixels>, Hsla)>>,
}
