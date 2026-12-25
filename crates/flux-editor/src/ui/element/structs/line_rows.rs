/// A line with rows on screen.
#[derive(Debug, Clone, Copy)]
pub(in crate::ui::element) struct LineRows {
    pub(in crate::ui::element) line: usize,
    /// The line's first display row (it may be above the screen).
    pub(in crate::ui::element) row: usize,
    /// The display rows the line takes.
    pub(in crate::ui::element) count: usize,
    /// Its rows on screen: `rows[first..first + shown]`.
    pub(in crate::ui::element) first: usize,
    pub(in crate::ui::element) shown: usize,
}
