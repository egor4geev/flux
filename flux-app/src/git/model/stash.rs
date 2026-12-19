//! The Stash tab's logic without a window: the rows of the stashes (repositories, stashes, their
//! files sorted by path), what was read of a stash's files, a stash's name, label, place and title,
//! the sides of its files' diffs, a stash's age, the repositories the Stash Changes dialog offers.

/// The enums, one per file.
mod enums {
    pub(super) mod stash_files;
    pub(super) mod stash_key;
    pub(super) mod stash_row_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod dialog_repo;
    pub(super) mod repo_stashes;
    pub(super) mod stash_row;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod ages;
    pub(super) mod stash_names;
    pub(super) mod stash_row;
    pub(super) mod stash_rows;
}

pub(crate) use enums::stash_files::StashFiles;
pub(crate) use enums::stash_key::StashKey;
pub(crate) use enums::stash_row_kind::StashRowKind;
pub(in crate::git) use implementations::ages::age;
pub(in crate::git) use implementations::ages::now_seconds;
pub(crate) use implementations::stash_names::diff_sides;
pub(crate) use implementations::stash_names::stash_label;
pub(crate) use implementations::stash_names::stash_name;
pub(in crate::git) use implementations::stash_names::stash_place;
pub(crate) use implementations::stash_names::stash_title;
pub(crate) use implementations::stash_rows::build_rows;
pub(in crate::git) use implementations::stash_rows::rows_under;
pub(in crate::git) use structs::dialog_repo::DialogRepo;
pub(crate) use structs::repo_stashes::RepoStashes;
pub(crate) use structs::stash_row::StashRow;
