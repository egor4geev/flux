use std::ops::Range;

use crate::model::scrollbar::MarkKind;

/// A mark laid out on the lane (y along the track, in window pixels).
#[derive(Debug, Clone, PartialEq)]
pub struct PixelMark {
    pub(crate) kind: MarkKind,
    pub(crate) top: f32,
    pub(crate) bottom: f32,
    pub(crate) lines: Range<usize>,
    pub(crate) target: usize,
}
