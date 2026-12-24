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
    pub(super) mod merge_dialog;
    pub(super) mod new_branch_dialog;
    pub(super) mod rebase_onto_dialog;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branch_keys;
    pub(super) mod checkout;
    pub(super) mod choosing;
    pub(super) mod deleting_and_restoring;
    pub(super) mod done;
    pub(super) mod helpers;
    pub(super) mod merge_and_rebase;
    pub(super) mod merge_dialog;
    pub(super) mod new_branch;
    pub(super) mod new_branch_dialog;
    pub(super) mod plugin_branches;
    pub(super) mod rebase_onto_dialog;
    pub(super) mod renaming;
    pub(super) mod revision_checkout;
}

pub use implementations::branch_keys::Confirm;
pub use implementations::branch_keys::Dismiss;
pub use implementations::branch_keys::init;
pub use implementations::branch_keys::{SelectNext, SelectPrevious};
pub use implementations::checkout::checkout_detached;
pub use implementations::checkout::checkout_ref;
pub use implementations::choosing::{choose_merge, choose_rebase};
pub use implementations::deleting_and_restoring::delete_ref;
pub use implementations::deleting_and_restoring::restore_ref;
pub use implementations::done::DECLINED;
pub use implementations::helpers::current_repo;
pub use implementations::merge_and_rebase::checkout_and_rebase;
pub use implementations::merge_and_rebase::merge;
pub use implementations::merge_and_rebase::rebase;
pub use implementations::new_branch::initial_branch_name;
pub use implementations::plugin_branches::checkout_for_plugin;
pub use implementations::plugin_branches::new_branch_for_plugin;
pub use implementations::renaming::rename_dialog;
pub use implementations::revision_checkout::checkout_revision_dialog;
pub use structs::done::Done;
pub use structs::merge_dialog::MergeDialog;
pub use structs::new_branch_dialog::NewBranchDialog;
pub use structs::rebase_onto_dialog::RebaseOntoDialog;

use enums::integration::Integration;
use enums::then::Then;
use implementations::checkout::{checkout_remote, run_checkout, untracked_in_the_way};
use implementations::done::Waiter;
use implementations::helpers::{current_label, local_name, notify, notify_error, titled};
use implementations::merge_and_rebase::integrate;
use implementations::new_branch::create_branch;

pub(crate) use crate::actions::NewBranchNamed;
