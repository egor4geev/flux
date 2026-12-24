//! The commit operations' logic without a window: what applies to the selected commits and their menu, how a
//! cherry-pick or revert ended, the reset modes with their labels and notes, a short hash, the
//! autostash's message, git's words for an empty commit.

/// The enums, one per file.
mod enums {
    pub(super) mod commit_action;
}
/// The structs, one per file.
mod structs {
    pub(super) mod applicable;
    pub(super) mod applied;
    pub(super) mod menu_item;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod applicable;
    mod commit_action;
    pub(super) mod menu_items;
    pub(super) mod messages;
    pub(super) mod reset_modes;
}

pub(crate) use enums::commit_action::CommitAction;
pub(crate) use implementations::applicable::applicable;
pub(crate) use implementations::menu_items::menu_items;
pub(crate) use implementations::messages::autostash_message;
pub(crate) use implementations::messages::check_tag_name;
pub(crate) use implementations::messages::is_empty_commit;
pub(crate) use implementations::messages::short;
pub(crate) use implementations::reset_modes::RESET_MODES;
pub(crate) use implementations::reset_modes::mode_label;
pub(crate) use implementations::reset_modes::mode_note;
pub(crate) use structs::applicable::Applicable;
pub(crate) use structs::applied::Applied;
pub(crate) use structs::menu_item::MenuItem;
