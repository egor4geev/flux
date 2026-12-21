use crate::editor::diagnostics::Severity;

// --- get_diagnostics ---

/// One problem for the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub(in crate::agents::model::tools) line: usize,
    pub(in crate::agents::model::tools) column: usize,
    pub(in crate::agents::model::tools) severity: Severity,
    pub(in crate::agents::model::tools) message: String,
    pub(in crate::agents::model::tools) origin: Option<String>,
}
