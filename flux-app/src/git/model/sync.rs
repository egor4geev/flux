//! Fetch, pull and Update Project without a window: the lines of a fetch's report, the remote a
//! pull starts with and a remote branch split by the remotes, the notifications of a pull and of
//! Update Project put together, whether a branch has diverged.

/// The structs, one per file.
mod structs {
    pub(super) mod update_summary;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod branch_update;
    pub(super) mod fetch;
    pub(super) mod pull;
    pub(super) mod update_project;
    pub(super) mod update_summary;
}

pub(in crate::git) use implementations::branch_update::is_diverged;
pub(in crate::git) use implementations::fetch::fetch_lines;
pub(in crate::git) use implementations::pull::{
    default_remote, pull_notification, split_remote_branch,
};
pub(in crate::git) use implementations::update_project::{summary_body, updated_line};
pub(in crate::git) use structs::update_summary::UpdateSummary;
