//! Branches and tags, as the Branches popup of JetBrains IDEs works with them: the local and remote
//! branches with their upstreams and how far apart they are, the recently checked out ones, tags;
//! checkout (a branch, a remote branch as a new tracking branch, a tag or a commit), new branch,
//! rename, delete (and restore), merge and rebase, comparing two revisions.
//!
//! Operations that local changes would get in the way of fail with git's error: [`crate::blocked_by`]
//! tells which files, and the window decides (smart checkout, force, cancel).

/// The structs, one per file.
mod structs {
    pub(super) mod r#ref;
    pub(super) mod refs;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod comparison;
    pub(super) mod integration;
    pub(super) mod listing;
    pub(super) mod management;
    mod r#ref;
    mod refs;
    pub(super) mod squash;
    pub(super) mod switching;
}

pub use crate::api::{DeletedBranch, MergeHow, RefKind};
pub use implementations::comparison::compare_commits;
pub use implementations::comparison::diff_changes;
pub use implementations::comparison::diff_files;
pub use implementations::comparison::resolve;
pub use implementations::comparison::unmerged_commits;
pub use implementations::integration::merge;
pub use implementations::integration::merge_as;
pub use implementations::integration::rebase;
pub use implementations::listing::RECENT_LIMIT;
pub use implementations::listing::refs;
pub use implementations::management::check_branch_name;
pub use implementations::management::create_branch;
pub use implementations::management::delete_branch;
pub use implementations::management::delete_remote_branch;
pub use implementations::management::delete_tag;
pub use implementations::management::is_not_fully_merged;
pub use implementations::management::rename_branch;
pub use implementations::management::restore_branch;
pub use implementations::management::restore_tag;
use implementations::squash::merge_squashed;
pub use implementations::switching::checkout;
pub use implementations::switching::checkout_remote;
pub use structs::r#ref::Ref;
pub use structs::refs::Refs;
