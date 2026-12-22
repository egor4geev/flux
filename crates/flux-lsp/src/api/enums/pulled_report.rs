//! Pulled diagnostics for one document.

use lsp_types::Diagnostic;

/// What a server said about one file's problems.
#[derive(Debug, Clone, PartialEq)]
pub enum PulledReport {
    /// All of them; `result_id` — what to name next time.
    Full {
        result_id: Option<String>,
        items: Vec<Diagnostic>,
    },
    /// The same as for the `previousResultId` sent.
    Unchanged { result_id: String },
}
