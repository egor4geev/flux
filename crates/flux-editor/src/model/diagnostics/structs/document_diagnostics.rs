use crate::model::diagnostics::Diagnostic;

/// The document's diagnostics, sorted by start.
#[derive(Debug, Clone, Default)]
pub struct Diagnostics {
    pub(in crate::model::diagnostics) items: Vec<Diagnostic>,
}
