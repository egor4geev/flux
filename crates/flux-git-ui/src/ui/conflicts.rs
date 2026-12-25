//! Conflicts, and how they are resolved.
//!
//! - **The Conflicts dialog** (`ResolveConflicts`, and right after an operation of the window stopped
//!   on conflicts via `GitEvent::ShowConflicts`): what the operation is, the conflicted files of every
//!   repository with what each side did, Accept Yours / Accept Theirs for the selected files (several
//!   with ⇧ / ⌘), Merge… — the merge tool for one file. A file that goes whole (binary, deleted on one
//!   side) has a note instead. The dialog follows the git status; what is resolved leaves the list with
//!   a line about it, and with nothing left the dialog says so and offers what concludes the operation:
//!   the commit window for a merge, Continue for a rebase, a cherry-pick or a revert, the stashes.
//! - **The operation in progress**: Continue (a merge is concluded by a commit instead), Skip Commit
//!   (a rebase) and Abort, each asked about first where something is lost; the simple actions act on
//!   the active file's repository if it is in the middle of one, otherwise on the first that is.
//!   One that waits with nothing to resolve says why: a commit to amend, a commit left empty.
//!
//! In a rebase git's "ours" is the branch being rebased onto and "theirs" the commit being
//! replayed: the columns and buttons name the sides by what they are ("Upstream", "Current").

/// The structs, one per file.
mod structs {
    pub(super) mod conflicts_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod conflicts_dialog;
    pub(super) mod conflicts_keys;
    mod conflicts_render;
    pub(super) mod operation_in_progress;
    pub(super) mod paused;
    mod selection;
    mod table;
}

pub use implementations::conflicts_keys::AcceptLeftColumn;
pub use implementations::conflicts_keys::AcceptRightColumn;
pub use implementations::conflicts_keys::Dismiss;
pub use implementations::conflicts_keys::ExtendNext;
pub use implementations::conflicts_keys::ExtendPrevious;
pub use implementations::conflicts_keys::MergeSelected;
pub use implementations::conflicts_keys::SelectNext;
pub use implementations::conflicts_keys::SelectPrevious;
pub use implementations::conflicts_keys::init;
pub use implementations::operation_in_progress::abort_operation;
pub use implementations::operation_in_progress::continue_operation;
pub use implementations::operation_in_progress::drop_emptied;
pub use implementations::operation_in_progress::repo_in_progress;
pub use implementations::operation_in_progress::skip_commit;
pub(crate) use implementations::paused::{nothing_to_apply, rebase_paused};
pub use structs::conflicts_dialog::ConflictsDialog;

use structs::conflicts_dialog::{OnCommit, OnMerge};
