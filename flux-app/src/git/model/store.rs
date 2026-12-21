//! The document type and window actions used with the shared repository model.
pub use crate::editor::repository::GitStore;
pub(crate) use crate::git::actions::{
    AbortRepoOperation, CheckoutAndRebase, CheckoutCommit, CheckoutRef, CherryPick,
    CompareWithCurrent, ContinueRepoOperation, DeleteRef, DiffWithWorkingTree, DropCommits,
    DropStash, EditCommitMessage, InteractiveRebase, MeldCommits, MergeRef, NewBranchFrom,
    NewTagAt, OpenCompareDiff, OpenMerge, PullRef, PushBranch, RebaseOnto, RenameBranch,
    ResetToCommit, RestoreRef, RevertCommits, ShowCommitInLog, ShowGitOutput, ShowHistory,
    SkipRepoCommit, UndoCommit, UpdateBranch,
};
pub(crate) use crate::git::api::GitEvent;
pub use crate::git::model::store_keys::workspace_actions;
pub use flux_git_store::actions::AbortOperation;
pub use flux_git_store::actions::Annotate;
pub use flux_git_store::actions::Branches;
pub use flux_git_store::actions::CheckoutRevision;
pub use flux_git_store::actions::Commit;
pub use flux_git_store::actions::ContinueOperation;
pub use flux_git_store::actions::Fetch;
pub use flux_git_store::actions::NewBranch;
pub use flux_git_store::actions::Pull;
pub use flux_git_store::actions::Push;
pub use flux_git_store::actions::Refresh;
pub use flux_git_store::actions::ResolveConflicts;
pub use flux_git_store::actions::ShowDiff;
pub use flux_git_store::actions::ShowFileHistory;
pub use flux_git_store::actions::ShowSelectionHistory;
pub use flux_git_store::actions::SkipCommit;
pub use flux_git_store::actions::StashChanges;
pub use flux_git_store::actions::ToggleCommitWindow;
pub use flux_git_store::actions::ToggleGitWindow;
pub use flux_git_store::actions::UnstashChanges;
pub use flux_git_store::actions::UpdateProject;
pub use flux_git_store::actions::init;
pub use flux_git_store::{
    Change, CheckoutDone, CheckoutMode, CheckoutTarget, error_notification, file_color,
    status_color,
};

pub use crate::base::components::CheckState;
