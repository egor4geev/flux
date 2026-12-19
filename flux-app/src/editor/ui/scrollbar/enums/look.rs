/// What the problems widget shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::editor::ui::scrollbar) enum Look {
    /// The green check.
    Clean,
    Counts {
        errors: usize,
        warnings: usize,
        infos: usize,
    },
}
