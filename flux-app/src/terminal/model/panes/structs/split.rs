use gpui::Axis;

use crate::terminal::model::panes::Pane;

/// Panes along one axis: side by side (`Horizontal`) or one above another (`Vertical`).
pub(crate) struct Split<T> {
    pub(crate) axis: Axis,
    pub(crate) children: Vec<Pane<T>>,
    /// Each child's share of the split's length; they add up to 1.
    pub(crate) ratios: Vec<f32>,
}
