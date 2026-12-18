//! Keeping up with the remotes, as JetBrains IDEs do: Update Project (⌘T outside a terminal; the
//! first time it asks Merge or Rebase, with "Don't show again" — the choice is in Settings), Pull…
//! (a dialog: remote, branch, merge / rebase / fast-forward only), Fetch, Update of a branch that
//! isn't checked out, Pull into the current branch from the branches popup, Push… of a chosen
//! branch. Progress is in the status bar (the git hub shows it), the result in a notification;
//! conflicts open the Conflicts dialog.

/// The structs, one per file.
mod structs {
    pub(super) mod pull_dialog;
    pub(super) mod update_dialog;
    pub(super) mod update_summary;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branch_update;
    pub(super) mod fetch;
    pub(super) mod pull;
    pub(super) mod pull_dialog;
    pub(super) mod sync_keys;
    pub(super) mod update_dialog;
    pub(super) mod update_project;
    pub(super) mod update_summary;
}

pub use implementations::sync_keys::Confirm;
pub use implementations::sync_keys::Dismiss;
pub use implementations::sync_keys::SelectNext;
pub use implementations::sync_keys::SelectPrevious;
pub use implementations::sync_keys::init;
pub use implementations::sync_keys::workspace_actions;
pub use implementations::update_project::update_project;
pub use structs::pull_dialog::PullDialog;
pub use structs::update_dialog::UpdateDialog;

use implementations::branch_update::update_branch;
use implementations::fetch::fetch_all;
use implementations::pull::{default_remote, open_pull, pull_ref, run_pull, split_remote_branch};
use implementations::update_project::{run_update, show_conflicts, summary_body, updated_line};
use structs::update_summary::UpdateSummary;
