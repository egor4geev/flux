use gpui::Hsla;

/// How to draw a highlight scope.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SyntaxStyle {
    pub color: Hsla,
    pub bold: bool,
    pub italic: bool,
}
