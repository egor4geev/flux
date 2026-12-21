use crate::project::services::state::WindowMode;

/// A window's frame: in screen coordinates, and how it is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SavedBounds {
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub mode: WindowMode,
}
