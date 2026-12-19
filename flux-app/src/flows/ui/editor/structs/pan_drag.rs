use gpui::{Pixels, Point};

/// Active canvas pan drag gesture state.
#[derive(Debug, Clone, Copy)]
pub(in crate::flows::ui) struct PanDrag {
    pub start_window: Point<Pixels>,
    pub orig_pan_x: f32,
    pub orig_pan_y: f32,
    pub moved: bool,
}
