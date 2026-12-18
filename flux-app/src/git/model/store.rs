//! Git of a window: the repositories of the project, what changed in them, the HEAD versions of the
//! open documents, what the next commit includes, and the operations (commit, rollback, push) — the
//! hub every git feature reads from, as `LspStore` is for language servers.
//!
//! Repositories are found once per project root (`flux_git::find_repos`): the one containing the
//! root and those nested in it; a file belongs to the innermost one. Each repository is watched
//! (`flux_git::RepoWatcher`): changes are coalesced and `git status` runs in the background, one at a
//! time per repository (events that arrive meanwhile start one more run). A move of HEAD (a commit,
//! a checkout, a reset — here or in a terminal) drops the HEAD versions read so far, and the
//! registered editors get their new base.
//!
//! Branches, tags and stashes of each repository are read in the background and kept here (the
//! branches popup, the title bar's incoming / outgoing counts, the Stash tab), re-read when refs
//! change. The operations of part 6.2 — checkout, branches, merge, rebase, fetch, pull, update,
//! stash, conflicts — run here in the background, one at a time per repository; they return their
//! result and leave the reporting (notifications, questions) to the flows of the window.
//!
//! What the commit includes (the checkboxes of the commit window and of the diff viewer) lives here:
//! by default every tracked change is included and untracked files are not, as in JetBrains IDEs;
//! the user's choices are kept per file and, for a partial commit, per hunk (by its line range in
//! the HEAD version, which doesn't move while HEAD doesn't).

/// The enums, one per file.
mod enums {
    pub(super) mod checkout_mode;
    pub(super) mod checkout_target;
}
/// The structs, one per file.
mod structs {
    pub(super) mod change;
    pub(super) mod checkout_done;
    pub(super) mod commit_template;
    pub(super) mod favorites;
    pub(super) mod git_repo;
    pub(super) mod git_store;
    pub(super) mod inclusion;
    pub(super) mod status_index;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod checkout_target;
    pub(super) mod debug_log;
    pub(super) mod error_cards;
    pub(super) mod favorites;
    pub(super) mod git_repo;
    pub(super) mod git_store;
    pub(super) mod head_branch;
    pub(super) mod inclusion;
    pub(super) mod status_colors;
    pub(super) mod status_index;
    pub(super) mod status_item;
    pub(super) mod store_keys;
}

pub use enums::checkout_mode::CheckoutMode;
pub use enums::checkout_target::CheckoutTarget;
pub(crate) use implementations::error_cards::error_notification;
pub use implementations::head_branch::read_branch;
pub use implementations::status_colors::file_color;
pub use implementations::status_colors::status_color;
pub use implementations::status_item::status_item;
pub use implementations::store_keys::AbortOperation;
pub use implementations::store_keys::Annotate;
pub use implementations::store_keys::Branches;
pub use implementations::store_keys::CheckoutRevision;
pub use implementations::store_keys::Commit;
pub use implementations::store_keys::ContinueOperation;
pub use implementations::store_keys::Fetch;
pub use implementations::store_keys::NewBranch;
pub use implementations::store_keys::Pull;
pub use implementations::store_keys::Push;
pub use implementations::store_keys::Refresh;
pub use implementations::store_keys::ResolveConflicts;
pub use implementations::store_keys::ShowDiff;
pub use implementations::store_keys::ShowFileHistory;
pub use implementations::store_keys::ShowSelectionHistory;
pub use implementations::store_keys::SkipCommit;
pub use implementations::store_keys::StashChanges;
pub use implementations::store_keys::ToggleCommitWindow;
pub use implementations::store_keys::ToggleGitWindow;
pub use implementations::store_keys::UnstashChanges;
pub use implementations::store_keys::UpdateProject;
pub use implementations::store_keys::init;
pub use implementations::store_keys::workspace_actions;
pub use structs::change::Change;
pub use structs::checkout_done::CheckoutDone;
pub use structs::commit_template::CommitTemplate;
pub use structs::git_repo::GitRepo;
pub use structs::git_store::GitStore;
pub use structs::inclusion::Inclusion;

use implementations::debug_log::log;
use implementations::error_cards::git_missing;
use structs::favorites::Favorites;
use structs::status_index::StatusIndex;

pub(crate) use crate::git::actions::{
    AbortRepoOperation, CheckoutAndRebase, CheckoutCommit, CheckoutRef, CherryPick,
    CompareWithCurrent, ContinueRepoOperation, DeleteRef, DiffWithWorkingTree, DropCommits,
    DropStash, EditCommitMessage, InteractiveRebase, MeldCommits, MergeRef, NewBranchFrom,
    NewTagAt, OpenCompareDiff, OpenMerge, PullRef, PushBranch, RebaseOnto, RenameBranch,
    ResetToCommit, RestoreRef, RevertCommits, ShowCommitInLog, ShowGitOutput, ShowHistory,
    SkipRepoCommit, UndoCommit, UpdateBranch,
};
pub(crate) use crate::git::api::GitEvent;

pub use crate::base::components::CheckState;
