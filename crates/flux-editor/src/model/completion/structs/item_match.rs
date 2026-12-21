#[derive(Debug, Clone, PartialEq)]
pub struct Match {
    pub(crate) item: usize,
    pub(in crate::model::completion) score: u32,
    /// The query starts the filter text (ignoring case): such matches go first.
    pub(in crate::model::completion) prefix: bool,
    /// Matched characters of the label, for highlighting.
    pub(crate) positions: Vec<usize>,
}
