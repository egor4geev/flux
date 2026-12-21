use gpui::Pixels;

/// A part of a text range on one row, in window coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    pub top: Pixels,
    pub left: Pixels,
    pub right: Pixels,
}
