//! The push dialog (⇧⌘K), as in JetBrains IDEs: per repository, the branch and where it goes
//! (`main → origin : main`; the target branch can be edited, a branch the remote doesn't have yet
//! is marked New), the commits that would be pushed and the files of the selected one; "Push" (↵),
//! "Force Push…" (with lease, after a question) and "Push tags". The push itself runs in the
//! background: its progress is in the status bar, the result in a notification. A push rejected
//! because the remote has commits the branch doesn't asks, as JetBrains' "Push Rejected" does,
//! whether to rebase or merge them first — then the branch is updated and pushed again.
//!
//! From the branches popup the dialog pushes a chosen local branch (`open_for_branch`) instead of
//! the current ones.

/// The structs, one per file.
mod structs {
    pub(super) mod loaded;
    pub(super) mod push_dialog;
    pub(super) mod push_repo;
    pub(super) mod pushed;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod push_dialog;
    pub(super) mod push_elements;
    pub(super) mod push_keys;
    pub(super) mod push_reading;
    pub(super) mod push_repo;
    pub(super) mod pushing;
}

pub(crate) use implementations::push_elements::age;
pub(crate) use implementations::push_elements::note;
pub(crate) use implementations::push_elements::now_seconds;
pub use implementations::push_keys::Confirm;
pub use implementations::push_keys::ConfirmTarget;
pub use implementations::push_keys::Dismiss;
pub use implementations::push_keys::SelectNext;
pub use implementations::push_keys::SelectPrevious;
pub use implementations::push_keys::init;
pub use implementations::push_keys::open;
pub use implementations::push_keys::open_for_branch;
pub use structs::push_dialog::PushDialog;

use implementations::push_reading::read_repo;
#[cfg(test)]
use implementations::pushing::is_rejected;
use implementations::pushing::push_and_report;
use structs::loaded::Loaded;
use structs::push_repo::PushRepo;
use structs::pushed::Pushed;
