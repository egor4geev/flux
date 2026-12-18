//! Commits, as the Commit tool window of JetBrains IDEs makes them: the commit is HEAD plus the
//! checked files — whole, or only the checked changes of a file (a partial commit) — whatever the
//! user's staging area holds. Files that are staged but not checked stay staged.
//!
//! How: a temporary index is filled from HEAD and the checked files (`GIT_INDEX_FILE`), `git commit`
//! runs on it (hooks, signing and the user's config apply as usual), and then the real index takes
//! the committed versions of those paths (`git reset -- <paths>`), so that they don't show up as
//! staged reverts.
//!
//! A merge in progress is concluded differently: its result is the real index (git put the merged
//! files there, the resolved conflicts were added), so the checked files go into the real index and
//! `git commit` makes the merge commit from it — with both parents, and with the local changes a
//! `merge --autostash` put away coming back after it. A merge is committed whole: partial content
//! and amending are refused, and so is a commit while conflicts are left.

/// The structs, one per file.
mod structs {
    pub(super) mod temp_index;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod creation;
    pub(super) mod messages;
    mod temp_index;
}

pub use crate::api::{CommitContent, CommitFile, CommitRequest, CommitResult};
pub use implementations::creation::commit;
pub use implementations::messages::head_message;
pub use implementations::messages::recent_messages;
use structs::temp_index::TempIndex;
