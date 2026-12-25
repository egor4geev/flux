//! Operations that can stop halfway — merge, rebase, cherry-pick, revert, unstash — and what is
//! known about the one in progress: what comes in, the step of a rebase, the prepared message; how
//! to continue, skip a commit or abort; and the errors that mean "your local changes are in the
//! way" (the smart checkout and the smart merge stash them).

/// The enums, one per file.
mod enums {
    pub(super) mod outcome;
    pub(super) mod pause;
}
/// The structs, one per file.
mod structs {
    pub(super) mod operation;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod blockers;
    pub(super) mod control;
    pub(super) mod outcomes;
    pub(super) mod pausing;
    pub(super) mod progress;
    pub(super) mod revisions;
}

pub use crate::api::Blocked;
pub use enums::outcome::Outcome;
pub use enums::pause::Pause;
pub use implementations::blockers::blocked_by;
pub use implementations::control::abort_operation;
pub use implementations::control::continue_operation;
pub use implementations::control::skip_commit;
pub(crate) use implementations::outcomes::integration_outcome;
pub(crate) use implementations::outcomes::step_outcome;
pub use implementations::pausing::drop_emptied;
pub(crate) use implementations::pausing::rebase_outcome;
pub use implementations::progress::operation;
pub(crate) use implementations::revisions::current_branch;
pub(crate) use implementations::revisions::has_unmerged;
pub(crate) use implementations::revisions::head_oid;
pub(crate) use implementations::revisions::rev_parse;
pub use structs::operation::Operation;
