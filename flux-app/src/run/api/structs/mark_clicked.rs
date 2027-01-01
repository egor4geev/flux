use flux_run::RunTarget;
use gpui::{Pixels, Point};

/// A mark in the code was clicked (an event of [`RunMarks`]).
///
/// [`RunMarks`]: crate::run::RunMarks
#[derive(Clone, Debug)]
pub(crate) struct MarkClicked {
    /// What it stands at.
    pub(crate) target: RunTarget,
    /// All the tests of its file; none without tests.
    pub(crate) all_tests: Option<RunTarget>,
    /// The caret stands in it: ⌃⇧R runs the same.
    pub(crate) at_caret: bool,
    /// Where its menu goes, in the window.
    pub(crate) position: Point<Pixels>,
}
