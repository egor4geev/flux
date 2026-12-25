/// Which islands stand beside the canvas and how wide they are, for a window of one size.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct PanelLayout {
    pub left: bool,
    pub left_width: f32,
    /// The left island lies over the canvas instead of standing beside it.
    pub left_over: bool,
    pub right: bool,
    pub right_width: f32,
    pub right_over: bool,
    /// The width left for the canvas and the Pulse under it.
    pub center_width: f32,
}
