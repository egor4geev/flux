#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor::ui::completion) struct Match {
    pub(in crate::editor::ui::completion) item: usize,
    pub(in crate::editor::ui::completion) score: u32,
    /// The query starts the filter text (ignoring case): such matches go first.
    pub(in crate::editor::ui::completion) prefix: bool,
    /// Matched characters of the label, for highlighting.
    pub(in crate::editor::ui::completion) positions: Vec<usize>,
}
