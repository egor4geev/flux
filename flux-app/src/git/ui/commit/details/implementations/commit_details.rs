//! Reading the details of the selected commits and the files they changed: the store's read (the
//! job is in `services::commit::details`, the files merged in `model::commit::details`).

use flux_git::GitError;
use gpui::Context;

use crate::git::GitStore;
use crate::git::model::commit::details::Details;
use crate::git::services::commit::details as details_services;

impl GitStore {
    /// The details of commits (newest first, at most
    /// [`MAX_COMMITS`](crate::git::services::commit::details::MAX_COMMITS)) and the files they changed
    /// together.
    pub(in crate::git::ui::commit::details) fn commits_details(
        &self,
        repo: usize,
        oids: Vec<String>,
        cx: &mut Context<Self>,
    ) -> gpui::Task<Result<Details, GitError>> {
        self.read(repo, cx, move |repo| {
            details_services::read_details(repo, &oids)
        })
    }
}
