/// How the lines wrap: the width and the indent of the wrapped parts.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WrapParams {
    /// The width a row's text may take, from the text's left edge.
    pub width: f32,
    /// The width of a space: tabs and the additional indent are counted in it.
    pub space: f32,
    /// Wrapped parts start at the line's indent.
    pub keep_indent: bool,
    /// Spaces added to the indent of the wrapped parts.
    pub extra_indent: u32,
}
