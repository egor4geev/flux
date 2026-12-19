#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) struct Match {
    pub(in crate::editor) item: usize,
    pub(in crate::editor::model::completion) score: u32,
    /// The query starts the filter text (ignoring case): such matches go first.
    pub(in crate::editor::model::completion) prefix: bool,
    /// Matched characters of the label, for highlighting.
    pub(in crate::editor) positions: Vec<usize>,
}
