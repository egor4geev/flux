/// The right side of a comparison: a revision is read in the background; a working copy is there
/// from the start.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::diff) enum RightState {
    Ready,
    Loading,
    /// The revision has no such file.
    Missing,
    /// Binary or too large.
    Unreadable,
}
