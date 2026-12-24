//! How wide the side areas of tabs are.

/// The shares of the editor area the side areas take; `None` — as wide as a new one.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct AreaWidths {
    pub left: Option<f32>,
    pub right: Option<f32>,
}
