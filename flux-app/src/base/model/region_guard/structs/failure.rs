use std::time::Instant;

/// A check that failed twice.
#[derive(Debug, Clone, PartialEq)]
pub struct Failure {
    pub error: String,
    pub at: Instant,
}
