//! Conflicts, as JetBrains IDEs resolve them.
//!
//! - **The Conflicts dialog** (`ResolveConflicts`, and right after an operation of the window stopped
//!   on conflicts — [`show_conflicts`]): the conflicted files of every repository with what each
//!   side did, Accept Yours / Accept Theirs for the selected files (several with ⇧ / ⌘), Merge… —
//!   the merge tool for one file. The dialog follows the git status; when nothing is left it says
//!   so and offers what concludes the operation: Commit… for a merge, Continue for a rebase, a
//!   cherry-pick or a revert, and Abort.
//! - **The operation in progress**: Continue (a merge is concluded by a commit instead), Skip Commit
//!   (a rebase) and Abort, each asked about first where something is lost; the simple actions act on
//!   the active file's repository if it is in the middle of one, otherwise on the first that is.
//! - When the last conflict of a repository is resolved (here, or in the merge tool), a
//!   notification suggests the next step.
//!
//! In a rebase git's "ours" is the branch being rebased onto and "theirs" the commit being
//! replayed: the columns and buttons name the sides by what they are ("Upstream", "Yours").

/// The enums, one per file.
mod enums {
    pub(super) mod row;
}
/// The structs, one per file.
mod structs {
    pub(super) mod conflicts_dialog;
    pub(super) mod from_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod conflicts_dialog;
    pub(super) mod conflicts_keys;
    pub(super) mod dialog_rows;
    pub(super) mod from_dialog;
    pub(super) mod operation_in_progress;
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
pub use implementations::conflicts_keys::show_conflicts;
pub use implementations::conflicts_keys::workspace_actions;
pub use implementations::operation_in_progress::abort_operation;
pub use implementations::operation_in_progress::continue_operation;
pub(crate) use implementations::operation_in_progress::describe;
pub(crate) use implementations::operation_in_progress::mergeable;
pub(crate) use implementations::operation_in_progress::notify_resolved;
pub(crate) use implementations::operation_in_progress::opened_from_dialog;
pub(crate) use implementations::operation_in_progress::remaining_after;
pub(crate) use implementations::operation_in_progress::side_changes;
pub(crate) use implementations::operation_in_progress::side_names;
pub use implementations::operation_in_progress::skip_commit;
pub use structs::conflicts_dialog::ConflictsDialog;

use enums::row::Row;
use implementations::dialog_rows::build_rows;
use implementations::operation_in_progress::repo_in_progress;
use structs::from_dialog::FromDialog;
