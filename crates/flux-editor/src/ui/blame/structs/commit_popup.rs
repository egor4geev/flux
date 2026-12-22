#[derive(Clone)]
pub(in crate::ui::blame) struct CommitPopup {
    pub(in crate::ui::blame) commit: usize,
    /// The line the mouse was on: the popup stands next to it.
    pub(in crate::ui::blame) line: usize,
}
