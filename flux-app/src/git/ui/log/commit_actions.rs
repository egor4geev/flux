//! Operations on commits of the log (part C of stage 6.3), as JetBrains' log context menu: Copy
//! Revision Number, Cherry-Pick; Checkout Revision (a detached HEAD, with a warning), Compare with
//! Local; Reset Current Branch to Here…, Revert Commit, Undo Commit; the history rewriting entries
//! (part D: Edit Commit Message…, Fixup / Squash Commits, Drop Commits, Interactively Rebase from
//! Here…); New Branch…, New Tag…; Go to Parent Commit.
//!
//! The operations run in the git hub (`impl GitStore` below); the flows here ask (the Reset
//! dialog, the tag name, Undo of a pushed commit) and report in notifications. Cherry-pick and
//! revert that stop on conflicts open the Conflicts dialog, as merges do.

/// The structs, one per file.
mod structs {
    pub(super) mod applicable;
    pub(super) mod applied;
    pub(super) mod reset_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod cherry_pick_and_revert;
    pub(super) mod commit_action_keys;
    pub(super) mod commit_menu;
    pub(super) mod helpers;
    pub(super) mod new_tag;
    pub(super) mod reset;
    pub(super) mod reset_dialog;
    pub(super) mod undo_commit;
}

pub use implementations::commit_action_keys::Confirm;
pub use implementations::commit_action_keys::Dismiss;
pub use implementations::commit_action_keys::SelectNext;
pub use implementations::commit_action_keys::SelectPrevious;
pub use implementations::commit_action_keys::init;
pub use implementations::commit_action_keys::workspace_actions;
pub use implementations::commit_menu::commit_menu;
pub use structs::reset_dialog::ResetDialog;

use implementations::cherry_pick_and_revert::{apply, skip_actions};
use implementations::helpers::{autostash_message, notify, notify_error, short};
use implementations::new_tag::new_tag;
use implementations::reset::{RESET_MODES, mode_label, mode_note, open_reset};
use implementations::undo_commit::undo_commit;
use structs::applicable::Applicable;
use structs::applied::Applied;

pub(crate) use crate::git::actions::OpenCommitFile;
