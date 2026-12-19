#[derive(Debug, Clone, Copy, PartialEq)]
pub(in crate::editor) struct Drag {
    pub(in crate::editor) vertical: bool,
    /// Where in the thumb the mouse took it, from its start.
    pub(in crate::editor) grab: f32,
    /// Where the press was, and whether the mouse has moved off it since.
    pub(in crate::editor) origin: f32,
    pub(in crate::editor) moved: bool,
}
