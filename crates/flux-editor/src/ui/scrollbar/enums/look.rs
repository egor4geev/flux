/// What the problems widget shows.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(in crate::ui::scrollbar) enum Look {
    /// The green check.
    Clean,
    Counts {
        errors: usize,
        warnings: usize,
        infos: usize,
    },
}
