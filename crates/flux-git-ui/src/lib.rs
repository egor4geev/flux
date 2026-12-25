//! Git in a project window, from the repository state in `GitStore` to the commit and stash panels, the log and its
//! graph, the branches popup and the dialogs for working with branches, remotes and conflicts.
//!
//! By layers: what other domains get (`api`), the actions with fields (`actions`), the store and the log's graph
//! (`model`), the views and dialogs (`ui`), and the bodies of the store's background jobs with the files it reads
//! (`services`).

/// The actions with fields: checkout, branches, rebase, push, stash, the log's filters and a commit's files.
pub mod actions;
/// The events the store, the commit window and the Git window hand the workspace.
pub mod api;
/// State and decisions: the repositories' store, the log's graph, the logic of the log and its commit operations, of
/// the commit pane, of the commit window's tree of changes, of the stashes' rows, of the branch flows, of the branches
/// popup's rows, of the push dialog, of the rebase plan, of the Conflicts dialog and of fetch, pull and Update Project;
/// why git failed with a server, the banner of an operation in progress, and what applies in the
/// menu of version control operations.
mod model {
    pub mod branches {
        pub mod dialogs;
        pub mod popup;
    }
    pub mod commit {
        pub mod details;
        pub mod panel;
    }
    pub mod conflicts;
    pub mod failures;
    pub mod graph;
    pub mod log {
        pub mod commit_actions;
        pub mod view;
    }
    pub mod operation;
    pub mod push;
    pub mod rebase;
    pub mod stash;
    pub mod store;
    pub mod sync;
    pub mod vcs_menu;
}
/// Views and dialogs: commit, log, branches, stash, push, rebase, compare, conflicts, sync, the Git window (under the
/// editor and as a big one), the status bar's item; what they share: the rows, chips and banners, the list of changed
/// files, the pane with a file's diff, and what they say of a failure.
mod ui {
    pub mod branches {
        pub mod dialogs;
        pub mod popup;
    }
    pub mod commit {
        pub mod details;
        pub mod panel;
        pub mod window;
    }
    pub mod log {
        pub mod commit_actions;
        pub mod view;
    }
    pub mod changed_files;
    pub mod compare;
    pub mod conflicts;
    pub mod diff_pane;
    pub mod failures;
    pub mod push;
    pub mod rebase;
    pub mod rows;
    pub mod stash;
    pub mod status_item;
    pub mod sync;
    pub mod vcs_menu;
    pub mod window;
}
/// Outside the window: the bodies of the store's background jobs, the branch read from `.git/HEAD`, the
/// favorites file, the log's reading, the commit operations' jobs, the commit pane's reading, the commit window's
/// files put back and its agent's message, the conflicted files after an unstash, what a push would send, restoring a
/// deleted remote branch, the rebase flows' reading and how a rewrite ended.
mod services {
    pub mod branches {
        pub mod dialogs;
    }
    pub mod commit {
        pub mod details;
        pub mod panel;
    }
    pub mod conflicts;
    pub mod log {
        pub mod commit_actions;
        pub mod view;
    }
    pub mod push;
    pub mod rebase;
    pub mod stash;
}

pub use model::graph;
pub use model::store::*;
pub use ui::branches::{dialogs as branch_dialogs, popup as branches_popup};
pub use ui::commit::details as commit_details;
pub use ui::commit::window as commit_window;
pub use ui::compare as compare_dialog;
pub use ui::log::commit_actions as log_actions;
pub use ui::rebase as rebase_dialog;
pub use ui::stash as stash_panel;
pub use ui::status_item::status_item;
pub use ui::{sync, vcs_menu, window};

/// The log at its old path `git::log`: its logic and its view.
pub mod log {
    pub use super::model::log::view::{
        LogScope, LogSelection, format_time, local_offset, relative_in_repo,
    };
    pub use super::ui::log::view::{FilterKind, GitLogView, SetRepo, init};
}

/// The push dialog at its old path `git::push_dialog`: its logic and its view.
pub mod push_dialog {
    pub use super::model::push::{age, now_seconds};

    pub use super::ui::push::{PushDialog, init};
}

/// The commit window at its old path `git::commit_panel`: its logic, its work outside the window and its view.
pub mod commit_panel {
    pub(crate) use super::model::commit::panel::row_id;
    pub use super::model::commit::panel::unified_diff;
    pub use super::services::commit::panel::restore_originals;
    pub(crate) use super::ui::commit::panel::confirm_rollback;
    pub use super::ui::commit::panel::{CommitAndPush, CommitPanel, CommitPanelEvent, init};
}

/// The Conflicts dialog at its old path `git::conflicts_dialog`: its logic and its view.
pub mod conflicts_dialog {
    pub use super::model::conflicts::opened_from_dialog;
    pub use super::ui::conflicts::{
        ConflictsDialog, abort_operation, continue_operation, drop_emptied, init, repo_in_progress,
        skip_commit,
    };
}
