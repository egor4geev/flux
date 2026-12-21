/// 2D point in either world space or canvas-local screen space.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Pt {
    pub x: f32,
    pub y: f32,
}
