use flux_agent::session::Question;

/// A question the console can answer: one question with a single choice.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::ui::console) struct QuickQuestion {
    pub(in crate::agents::ui::console) request: String,
    pub(in crate::agents::ui::console) questions: Vec<Question>,
    /// The question shown: the first one not answered yet.
    pub(in crate::agents::ui::console) step: usize,
    /// The options picked on it.
    pub(in crate::agents::ui::console) chosen: Vec<usize>,
}
