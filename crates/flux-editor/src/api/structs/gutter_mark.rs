use gpui::SharedString;

use crate::api::GutterMarkState;

/// A button in the gutter, by the number of a line: something there can be run.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GutterMark {
    /// From 0. It follows the edits until the marks are set again.
    pub line: usize,
    pub state: GutterMarkState,
    pub tooltip: SharedString,
}
