//! Working tree status: `git status --porcelain=v2 -z --branch --untracked-files=all`.
//!
//! Like JetBrains IDEs without the staging area, a file's status is its change against HEAD as a
//! whole: whether a modification is staged or not doesn't matter to the commit window, the gutter
//! or the tree ([`StatusEntry::staged`] and [`StatusEntry::unstaged`] keep the details).

/// The enums, one per file.
mod enums {
    pub(super) mod conflict_kind;
}
/// The structs, one per file.
mod structs {
    pub(super) mod branch_state;
    pub(super) mod file_change;
    pub(super) mod status_entry;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod branch_state;
    mod conflict_kind;
    pub(super) mod inspection;
    pub(super) mod name_status;
    pub(super) mod porcelain;
}

pub use crate::api::{FileStatus, RepoState, RepoStatus};
pub use enums::conflict_kind::ConflictKind;
pub use implementations::inspection::ignored_paths;
pub use implementations::inspection::repo_state;
pub use implementations::inspection::status;
pub use implementations::inspection::untracked_dirs;
pub(crate) use implementations::name_status::parse_name_status;
pub use implementations::porcelain::parse;
pub use structs::branch_state::BranchState;
pub use structs::file_change::FileChange;
pub use structs::status_entry::StatusEntry;
