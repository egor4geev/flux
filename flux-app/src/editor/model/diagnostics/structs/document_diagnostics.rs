use crate::editor::model::diagnostics::Diagnostic;

/// The document's diagnostics, sorted by start.
#[derive(Debug, Clone, Default)]
pub struct Diagnostics {
    pub(in crate::editor::model::diagnostics) items: Vec<Diagnostic>,
}
