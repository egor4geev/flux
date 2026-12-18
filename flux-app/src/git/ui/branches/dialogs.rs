//! Branch operations and their dialogs, as in JetBrains IDEs: checkout (with the Smart Checkout
//! question when local changes are in the way), New Branch… (from the current branch or a chosen
//! one), Rename…, Delete (with the "not fully merged" question; a notification offers Restore and
//! deleting the tracked branch), Checkout Tag or Revision…, Merge into the current branch, Rebase
//! onto, Checkout and Rebase.
//!
//! The operations run in the git hub (`GitStore`) in the background; the flows here ask what has to
//! be asked (system dialogs) and tell how it went (notifications). An operation that stops on
//! conflicts opens the Conflicts dialog.

/// The enums, one per file.
mod enums {
    pub(super) mod integration;
    pub(super) mod then;
}
/// The structs, one per file.
mod structs {
    pub(super) mod done;
    pub(super) mod new_branch_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branch_keys;
    pub(super) mod checkout;
    pub(super) mod deleting_and_restoring;
    pub(super) mod done;
    pub(super) mod helpers;
    pub(super) mod merge_and_rebase;
    pub(super) mod new_branch;
    pub(super) mod new_branch_dialog;
    pub(super) mod plugin_branches;
    pub(super) mod renaming;
    pub(super) mod revision_checkout;
}

pub use implementations::branch_keys::Confirm;
pub use implementations::branch_keys::Dismiss;
pub use implementations::branch_keys::init;
pub use implementations::branch_keys::workspace_actions;
pub use implementations::checkout::checkout_detached;
pub(crate) use implementations::done::DECLINED;
pub(crate) use implementations::new_branch::common_prefixes;
pub(crate) use implementations::new_branch::new_branch_error;
pub(crate) use implementations::plugin_branches::checkout_for_plugin;
pub(crate) use implementations::plugin_branches::new_branch_for_plugin;
#[cfg(test)]
pub(crate) use implementations::renaming::rename_error;
pub(crate) use structs::done::Done;
pub use structs::new_branch_dialog::NewBranchDialog;

use enums::integration::Integration;
use enums::then::Then;
use implementations::checkout::{
    checkout_ref, checkout_remote, run_checkout, untracked_in_the_way,
};
use implementations::deleting_and_restoring::{delete_ref, restore_ref};
use implementations::done::{Waiter, in_the_way};
use implementations::helpers::{
    current_label, current_repo, listed, local_name, notify, notify_error, short, titled,
};
use implementations::merge_and_rebase::{checkout_and_rebase, integrate, merge, rebase};
use implementations::new_branch::{create_branch, new_branch};
use implementations::renaming::rename;
use implementations::revision_checkout::checkout_revision;

pub(crate) use crate::git::actions::NewBranchNamed;
