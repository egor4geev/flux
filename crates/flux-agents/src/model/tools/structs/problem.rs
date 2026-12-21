use flux_editor::diagnostics::Severity;

// --- get_diagnostics ---

/// One problem for the model.
#[derive(Debug, Clone, PartialEq)]
pub struct Problem {
    pub(in crate::model::tools) line: usize,
    pub(in crate::model::tools) column: usize,
    pub(in crate::model::tools) severity: Severity,
    pub(in crate::model::tools) message: String,
    pub(in crate::model::tools) origin: Option<String>,
}
