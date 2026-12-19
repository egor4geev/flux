use flux_git::{Operation, Outcome};

/// How a rewrite ended, read right after it (the store's status comes later).
pub(in crate::git) struct Ended {
    pub(in crate::git) outcome: Outcome,
    pub(in crate::git) operation: Operation,
    pub(in crate::git) conflicts: bool,
}
