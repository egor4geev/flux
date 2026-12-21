/// Visible padding insets inside the canvas viewport occupied by open overlay panels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ViewportInsets {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}
