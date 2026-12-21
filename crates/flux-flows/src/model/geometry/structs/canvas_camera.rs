/// Camera transform for the infinite workflow canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CanvasCamera {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}
