#[derive(Clone)]
pub(in crate::editor::ui::blame) struct CommitPopup {
    pub(in crate::editor::ui::blame) commit: usize,
    /// The line the mouse was on: the popup stands next to it.
    pub(in crate::editor::ui::blame) line: usize,
}
