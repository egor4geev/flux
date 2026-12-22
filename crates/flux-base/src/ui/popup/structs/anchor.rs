use gpui::Pixels;

/// A text position on screen, in window coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Left edge of the character at the position.
    pub x: Pixels,
    pub line_top: Pixels,
    pub line_bottom: Pixels,
}
