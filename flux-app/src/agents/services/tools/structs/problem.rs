use crate::editor::diagnostics::Severity;

// --- get_diagnostics ---

/// One problem for the model.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::agents::services::tools) struct Problem {
    pub(in crate::agents::services::tools) line: usize,
    pub(in crate::agents::services::tools) column: usize,
    pub(in crate::agents::services::tools) severity: Severity,
    pub(in crate::agents::services::tools) message: String,
    pub(in crate::agents::services::tools) origin: Option<String>,
}
