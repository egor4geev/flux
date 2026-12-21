//! The commit operations' logic without a window: what applies to the selected commits, how a
//! cherry-pick or revert ended, the reset modes with their labels and notes, a short hash, the
//! autostash's message, git's words for an empty commit.

/// The structs, one per file.
mod structs {
    pub(super) mod applicable;
    pub(super) mod applied;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod applicable;
    pub(super) mod messages;
    pub(super) mod reset_modes;
}

pub(crate) use implementations::applicable::applicable;
pub(crate) use implementations::messages::autostash_message;
pub(crate) use implementations::messages::is_empty_commit;
pub(crate) use implementations::messages::short;
pub(crate) use implementations::reset_modes::RESET_MODES;
pub(crate) use implementations::reset_modes::mode_label;
pub(crate) use implementations::reset_modes::mode_note;
pub(crate) use structs::applicable::Applicable;
pub(crate) use structs::applied::Applied;
