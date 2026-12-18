use flux_git::{Operation, Outcome};

/// How a rewrite ended, read right after it (the store's status comes later).
pub(in crate::git::ui::rebase) struct Ended {
    pub(in crate::git::ui::rebase) outcome: Outcome,
    pub(in crate::git::ui::rebase) operation: Operation,
    pub(in crate::git::ui::rebase) conflicts: bool,
}
