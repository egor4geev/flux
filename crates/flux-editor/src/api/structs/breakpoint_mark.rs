use gpui::SharedString;

use crate::api::BreakpointSign;

/// A breakpoint in the gutter, before the number of its line.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BreakpointMark {
    /// Whose it is: up to who sets the marks.
    pub id: u64,
    /// From 0. It follows the edits until the marks are set again.
    pub line: usize,
    pub sign: BreakpointSign,
    /// All breakpoints are muted: the same shape, paler.
    pub muted: bool,
    pub tooltip: SharedString,
}
