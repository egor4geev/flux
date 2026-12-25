//! The actions with fields of the Git windows: checkout and branches, merge and rebase, push and pull,
//! comparing, the log's operations on commits, the log's filters, a commit's files and the stash. The
//! actions without fields stay with their key bindings in the views; the handlers live with the views
//! and the window.

use std::path::PathBuf;

use flux_editor::api::Location;
use flux_git::RefKind;
use gpui::Action;

use crate::log::FilterKind;

// --- Actions with data: the branches popup, notifications and banners dispatch them; the window
// handles them (`workspace_actions` of the module that owns the flow). Not in the palette. ---

/// Checkout of a branch, a remote branch (a new local one tracking it, or the existing one) or a
/// tag.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct CheckoutRef {
    pub repo: usize,
    pub name: String,
    pub kind: RefKind,
}

/// New Branch… from `start` (a branch, a tag, a commit).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct NewBranchFrom {
    pub repo: usize,
    pub start: String,
}

/// Rename… of a local branch.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct RenameBranch {
    pub repo: usize,
    pub name: String,
}

/// Delete of a branch (local or remote) or a tag, with the questions it needs.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct DeleteRef {
    pub repo: usize,
    pub name: String,
    pub kind: RefKind,
}

/// Restore of a deleted branch (or tag) at its commit: the notification after a delete.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct RestoreRef {
    pub repo: usize,
    pub name: String,
    pub oid: String,
    pub kind: RefKind,
}

/// Merge `name` into the current branch.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct MergeRef {
    pub repo: usize,
    pub name: String,
}

/// Rebase the current branch onto `onto`.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct RebaseOnto {
    pub repo: usize,
    pub onto: String,
}

/// Checkout `branch` and rebase it onto `onto` (the current branch).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct CheckoutAndRebase {
    pub repo: usize,
    pub branch: String,
    pub onto: String,
}

/// Pull a remote branch ("origin/feature/x") into the current one.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct PullRef {
    pub repo: usize,
    pub name: String,
    pub rebase: bool,
}

/// Update of a local branch: the current one — Update Project for its repository; another one — a
/// fast-forward from its upstream.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct UpdateBranch {
    pub repo: usize,
    pub name: String,
}

/// Push… of a local branch (the push dialog for it).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct PushBranch {
    pub repo: usize,
    pub name: String,
}

/// Compare with Current: the commits and the files that differ from the current branch.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct CompareWithCurrent {
    pub repo: usize,
    pub name: String,
}

/// Show Diff with Working Tree: the files that differ from a revision.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct DiffWithWorkingTree {
    pub repo: usize,
    pub name: String,
}

/// Another side of the open comparison; `None` on the right — the working copy.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = compare_dialog, no_json)]
pub(crate) struct PickCompared {
    pub(crate) left: bool,
    pub(crate) name: Option<String>,
}

/// Continue / abort / skip in one repository (the commit window's banner).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct ContinueRepoOperation {
    pub repo: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct AbortRepoOperation {
    pub repo: usize,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct SkipRepoCommit {
    pub repo: usize,
}

/// A rebase goes on without the commit nothing is left of (the notification about it).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct DropEmptiedCommit {
    pub repo: usize,
}

/// The merge tool for a conflicted file.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct OpenMerge {
    pub repo: usize,
    pub path: PathBuf,
}

/// Drop a stash (the notification after an unstash that conflicted).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct DropStash {
    pub repo: usize,
    pub oid: String,
}

pub use flux_editor::actions::OpenCompareDiff;

// --- Actions of part 6.3: the log, the commit pane, operations on commits, rewriting history,
// annotations. `oids` of several commits are newest first, as the log shows them. ---

/// Checkout of a commit: a detached HEAD, with a warning.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct CheckoutCommit {
    pub repo: usize,
    pub oid: String,
}

/// New Tag… at a commit.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct NewTagAt {
    pub repo: usize,
    pub oid: String,
}

/// Cherry-pick commits onto the current branch.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct CherryPick {
    pub repo: usize,
    pub oids: Vec<String>,
}

/// Revert commits.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct RevertCommits {
    pub repo: usize,
    pub oids: Vec<String>,
}

/// Reset Current Branch to Here…: the dialog with soft / mixed / hard / keep.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct ResetToCommit {
    pub repo: usize,
    pub oid: String,
}

/// Undo Commit: the last commit goes back to the changes (not pushed yet).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct UndoCommit {
    pub repo: usize,
    pub oid: String,
}

/// Edit Commit Message…
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct EditCommitMessage {
    pub repo: usize,
    pub oid: String,
}

/// Fixup… / Squash Into…: `oids` meld into `target` (fixup keeps its message, squash asks for
/// one).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct MeldCommits {
    pub repo: usize,
    pub target: String,
    pub oids: Vec<String>,
    pub squash: bool,
}

/// Drop Commits.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct DropCommits {
    pub repo: usize,
    pub oids: Vec<String>,
}

/// Interactively Rebase from Here…: the plan dialog from this commit up to HEAD.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct InteractiveRebase {
    pub repo: usize,
    pub oid: String,
}

/// The interactive rebase of the current branch's own commits onto a branch ("Interactive…" of the Rebase window).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct InteractiveRebaseOnto {
    pub repo: usize,
    pub onto: String,
}

// The branch dialogs' action.

/// "New Branch 'name'…" of the branches popup: the New Branch dialog with the name filled in.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct NewBranchNamed {
    pub repo: usize,
    pub start: String,
    pub name: String,
}

// The commit window's action.

/// Puts a message from the history into the field (by its index in the list).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = commit_panel, no_json)]
pub struct UseMessage(pub usize);

// The log's actions.

/// A filter chosen in a filter menu.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git_log, no_json)]
pub struct SetBranchFilter {
    pub branch: Option<String>,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git_log, no_json)]
pub struct SetUserFilter {
    pub user: Option<String>,
}

/// The last `days` days; `None` — any date.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git_log, no_json)]
pub struct SetDateFilter {
    pub days: Option<u32>,
}

/// Type a filter's value in the filter bar (a user, a date, a path).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git_log, no_json)]
pub struct EditFilter {
    pub kind: FilterKind,
}

#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git_log, no_json)]
pub struct SetRepo {
    pub repo: usize,
}

// The actions of the log's operations on commits.

/// Copy Revision Number: the hashes of the selected commits, one per line.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct CopyRevisionNumber {
    pub oids: Vec<String>,
}

/// Jump to Source of a commit's file (F4 in the commit pane): the file in its tab.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct OpenCommitFile {
    pub path: PathBuf,
}

/// Jump to Source of a diff beside a list (a file's history, a comparison): the file at that line.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct OpenSource {
    pub location: Location,
}

/// Skip of the commit a cherry-pick or a revert stopped on (the notification above).
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = git, no_json)]
pub struct SkipApplied {
    pub repo: usize,
    pub revert: bool,
}

// The stash panel's actions.

/// Stash Selected Files… from the commit window: the dialog for these paths of a repository.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = stash_panel, no_json)]
pub struct StashSelected {
    pub repo: usize,
    /// Relative to the working tree, `/`.
    pub paths: Vec<String>,
    /// Some of them are untracked: the stash takes untracked files too.
    pub untracked: bool,
}

/// Unstash as Branch…: the dialog for the new branch's name.
#[derive(Clone, PartialEq, Debug, Action)]
#[action(namespace = stash_panel, no_json)]
pub struct UnstashToBranch {
    pub repo: usize,
    pub oid: String,
}

pub use flux_git_store::actions::{ShowCommitInLog, ShowGitOutput, ShowHistory};
