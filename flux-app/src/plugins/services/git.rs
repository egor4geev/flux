//! A plugin's work with Git (plugin API 0.3, part 10.3): the branches of a repository, a new branch
//! and a checkout the way the Branches popup does them (local changes come along; Smart Checkout
//! asks when they'd be in the way; Flux's own messages), the end going back as `git-done`; and the
//! plugin's commit message template — it fills an empty message in the commit window (and is
//! withdrawn when unedited, as `MERGE_MSG`), and a message generated with Claude starts with its
//! prefix. Permissions are checked by `flux-plugin`. The quiet new branch and checkout (API 0.6,
//! the bot's part 3 — a task's action run from the phone) are the same flows asking nothing:
//! changes in the way end them with why ([`crate::git::branch_dialogs::Done`]), and nothing changes.
//!
//! The repository is the one whose work tree holds `root` (a path of `git.repositories`); the
//! branches are read anew for every call (the store reads its own lazily, for the popup).

/// The structs, one per file.
mod structs {
    pub(super) mod operation;
    pub(super) mod waiting;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod branches;
    pub(super) mod completion;
    mod waiting;
}

pub(crate) use implementations::branches::{branches, checkout, new_branch, set_commit_template};
use implementations::completion::{git_done, waiting};
pub(crate) use structs::operation::Operation;
use structs::waiting::Waiting;
