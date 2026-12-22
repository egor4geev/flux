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

pub(crate) use implementations::branch_update::is_diverged;
pub(crate) use implementations::fetch::fetch_lines;
pub(crate) use implementations::pull::{default_remote, pull_notification, split_remote_branch};
pub(crate) use implementations::update_project::{summary_body, updated_line};
pub(crate) use structs::update_summary::UpdateSummary;
