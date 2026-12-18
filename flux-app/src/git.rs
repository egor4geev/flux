//! Git in a project window, from the repository state in `GitStore` to the commit and stash panels, the log and its
//! graph, the branches popup and the dialogs for working with branches, remotes and conflicts.

pub(crate) mod branch_dialogs;
pub(crate) mod branches_popup;
pub(crate) mod commit_details;
pub(crate) mod commit_panel;
pub(crate) mod compare_dialog;
pub(crate) mod conflicts_dialog;
pub(crate) mod graph;
pub(crate) mod log;
pub(crate) mod sync;
pub(crate) mod window;

pub(crate) mod log_actions;
pub(crate) mod push_dialog;
pub(crate) mod rebase_dialog;
pub(crate) mod stash_panel;
pub(crate) mod vcs_menu;

pub(crate) mod store;

pub(crate) use store::*;
