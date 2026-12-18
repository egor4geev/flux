use std::ops::Range;

use crate::editor::model::diagnostics::Severity;

#[derive(Debug, Clone, PartialEq)]
pub struct Diagnostic {
    /// Character range in the document; may be empty (drawn as one character wide).
    pub range: Range<usize>,
    pub severity: Severity,
    pub message: String,
    /// "rustc", "clippy", …
    pub source: Option<String>,
    pub code: Option<String>,
    /// The server that published it (the hub's server id).
    pub owner: u64,
}
