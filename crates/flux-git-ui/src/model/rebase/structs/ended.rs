use flux_git::{Operation, Outcome};

/// How a rewrite ended, read right after it (the store's status comes later).
pub(crate) struct Ended {
    pub(crate) outcome: Outcome,
    pub(crate) operation: Operation,
    pub(crate) conflicts: bool,
}
