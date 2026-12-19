use flux_agent::session::Question;

/// A question the console can answer: one question with a single choice.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents) struct QuickQuestion {
    pub(in crate::agents) request: String,
    pub(in crate::agents) questions: Vec<Question>,
    /// The question shown: the first one not answered yet.
    pub(in crate::agents) step: usize,
    /// The options picked on it.
    pub(in crate::agents) chosen: Vec<usize>,
}
