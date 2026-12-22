use flux_agent::session::Question;

/// A question the console can answer: one question with a single choice.
#[derive(Debug, Clone, PartialEq)]
pub(crate) struct QuickQuestion {
    pub(crate) request: String,
    pub(crate) questions: Vec<Question>,
    /// The question shown: the first one not answered yet.
    pub(crate) step: usize,
    /// The options picked on it.
    pub(crate) chosen: Vec<usize>,
}
