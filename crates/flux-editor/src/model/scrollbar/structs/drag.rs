#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Drag {
    pub(crate) vertical: bool,
    /// Where in the thumb the mouse took it, from its start.
    pub(crate) grab: f32,
    /// Where the press was, and whether the mouse has moved off it since.
    pub(crate) origin: f32,
    pub(crate) moved: bool,
}
