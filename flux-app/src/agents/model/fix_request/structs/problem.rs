//! A problem as a "fix problems" request names it.

use crate::editor::diagnostics::Severity;

/// A problem as a request names it: where (1-based), how bad, what.
#[derive(Clone, PartialEq, Debug)]
pub struct Problem {
    pub line: usize,
    pub column: usize,
    pub severity: Severity,
    pub message: String,
    /// "rustc E0308".
    pub origin: Option<String>,
}
