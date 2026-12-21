//! Git in a project window, from the repository state in `GitStore` to the commit and stash panels, the log and its
//! graph, the branches popup and the dialogs for working with branches, remotes and conflicts.
//!
//! By layers: what other domains get (`api`), the actions with fields (`actions`), the store and the log's graph
//! (`model`), the views and dialogs (`ui`), and the bodies of the store's background jobs with the files it reads
//! (`services`).

/// The actions with fields: checkout, branches, rebase, push, stash, the log's filters and a commit's files.
pub(crate) mod actions;
/// The events the store, the commit window and the Git window hand the workspace.
pub(crate) mod api;
/// State and decisions: the repositories' store, the log's graph, the logic of the log and its commit operations, of
/// the commit pane, of the commit window's tree of changes, of the stashes' rows, of the branch flows, of the branches
/// popup's rows, of the push dialog, of the rebase plan, of the Conflicts dialog and of fetch, pull and Update Project.
mod model {
    pub(crate) mod branches {
        pub(crate) mod dialogs;
        pub(crate) mod popup;
    }
    pub(crate) mod commit {
        pub(crate) mod details;
        pub(crate) mod panel;
    }
    pub(crate) mod conflicts;
    pub(crate) mod graph;
    pub(crate) mod log {
        pub(crate) mod commit_actions;
        pub(crate) mod view;
    }
    pub(crate) mod push;
    pub(crate) mod rebase;
    pub(crate) mod stash;
    pub(crate) mod store;
    pub(crate) mod store_keys;
    pub(crate) mod sync;
}
/// Views and dialogs: commit, log, branches, stash, push, rebase, compare, conflicts, sync, the Git window, the
/// status bar's item.
mod ui {
    pub(crate) mod branches {
        pub(crate) mod dialogs;
        pub(crate) mod popup;
    }
    pub(crate) mod commit {
        pub(crate) mod details;
        pub(crate) mod panel;
    }
    pub(crate) mod log {
        pub(crate) mod commit_actions;
        pub(crate) mod view;
    }
    pub(crate) mod compare;
    pub(crate) mod conflicts;
    pub(crate) mod push;
    pub(crate) mod rebase;
    pub(crate) mod stash;
    pub(crate) mod status_item;
    pub(crate) mod sync;
    pub(crate) mod vcs_menu;
    pub(crate) mod window;
}
/// Outside the window: the bodies of the store's background jobs, the branch read from `.git/HEAD`, the
/// favorites file, the log's reading, the commit operations' jobs, the commit pane's reading, the commit window's
/// files put back and its agent's message, the conflicted files after an unstash, what a push would send, restoring a
/// deleted remote branch, the rebase flows' reading and how a rewrite ended.
mod services {
    pub(crate) mod branches {
        pub(crate) mod dialogs;
    }
    pub(crate) mod commit {
        pub(crate) mod details;
        pub(crate) mod panel;
    }
    pub(crate) mod log {
        pub(crate) mod commit_actions;
        pub(crate) mod view;
    }
    pub(crate) mod push;
    pub(crate) mod rebase;
    pub(crate) mod stash;
}

pub(crate) use model::graph;
pub(crate) use model::store::*;
pub(crate) use ui::branches::{dialogs as branch_dialogs, popup as branches_popup};
pub(crate) use ui::commit::details as commit_details;
pub(crate) use ui::compare as compare_dialog;
pub(crate) use ui::log::commit_actions as log_actions;
pub(crate) use ui::rebase as rebase_dialog;
pub(crate) use ui::stash as stash_panel;
pub(crate) use ui::status_item::status_item;
pub(crate) use ui::{sync, vcs_menu, window};

/// The log at its old path `git::log`: its logic and its view.
pub(crate) mod log {
    pub(crate) use super::model::log::view::{
        LogScope, LogSelection, format_time, local_offset, relative_in_repo,
    };
    pub(crate) use super::ui::log::view::{FilterKind, GitLogView, SetRepo, init, selected_bg};
}

/// The push dialog at its old path `git::push_dialog`: its logic and its view.
pub(crate) mod push_dialog {
    pub(crate) use super::model::push::{age, now_seconds};
    pub(crate) use super::ui::push::{init, note, open, open_for_branch};
}

/// The commit window at its old path `git::commit_panel`: its logic, its work outside the window and its view.
pub(crate) mod commit_panel {
    pub(crate) use super::model::commit::panel::{row_id, unified_diff};
    pub(crate) use super::services::commit::panel::restore_originals;
    pub(crate) use super::ui::commit::panel::{
        CommitAndPush, CommitPanel, CommitPanelEvent, confirm_rollback, init, selection,
    };
}

/// The Conflicts dialog at its old path `git::conflicts_dialog`: its logic and its view.
pub(crate) mod conflicts_dialog {
    pub(crate) use super::model::conflicts::{opened_from_dialog, remaining_after};
    pub(crate) use super::ui::conflicts::{
        init, notify_resolved, show_conflicts, workspace_actions,
    };
}
