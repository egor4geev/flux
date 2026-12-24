use crate::model::diagnostics::Diagnostic;

/// The document's diagnostics, sorted by start.
#[derive(Debug, Clone, Default)]
pub struct Diagnostics {
    pub(in crate::model::diagnostics) items: Vec<Diagnostic>,
    /// Answers of a server about what it also published (one code, one place): kept aside, they show
    /// if the published one goes.
    pub(in crate::model::diagnostics) repeated: Vec<Diagnostic>,
    /// Counts the changes: those who keep the document's problems look again when it grows.
    pub(in crate::model::diagnostics) revision: u64,
}
