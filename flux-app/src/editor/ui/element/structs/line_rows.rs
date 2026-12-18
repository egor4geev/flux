/// A line with rows on screen.
#[derive(Debug, Clone, Copy)]
pub(in crate::editor::ui::element) struct LineRows {
    /// The line's first display row (it may be above the screen).
    pub(in crate::editor::ui::element) row: usize,
    /// The display rows the line takes.
    pub(in crate::editor::ui::element) count: usize,
    /// Its rows on screen: `rows[first..first + shown]`.
    pub(in crate::editor::ui::element) first: usize,
    pub(in crate::editor::ui::element) shown: usize,
}
