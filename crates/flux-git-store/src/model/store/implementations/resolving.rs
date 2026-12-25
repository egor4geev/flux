//! An operation that stopped: its conflicts are resolved, then it goes on, passes a commit over or is
//! aborted.

use flux_git::{ConflictSide, GitError, Outcome};
use gpui::{Context, Task};

use crate::api::GitDocument;
use crate::model::store::GitStore;
use flux_base::i18n::tr;

impl<E: GitDocument> GitStore<E> {
    /// Resolves conflicted files by taking one side whole.
    pub fn accept_side(
        &mut self,
        repo: usize,
        paths: Vec<String>,
        side: ConflictSide,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), GitError>> {
        self.run(repo, tr("Resolving…"), cx, move |repo| {
            flux_git::conflict::accept_side(repo, &paths, side)
        })
    }

    /// Marks a conflicted file resolved, writing the merge tool's result first.
    pub fn mark_resolved(
        &mut self,
        repo: usize,
        relative: &str,
        content: Option<Vec<u8>>,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), GitError>> {
        let relative = relative.to_string();
        self.run(repo, tr("Resolving…"), cx, move |repo| {
            flux_git::conflict::mark_resolved(repo, &relative, content.as_deref())
        })
    }

    /// Continues the operation in progress (rebase, cherry-pick, revert).
    pub fn continue_operation(
        &mut self,
        repo: usize,
        cx: &mut Context<Self>,
    ) -> Task<Result<Outcome, GitError>> {
        let state = self.operation(repo).state;
        self.run(repo, tr("Continuing…"), cx, move |repo| {
            flux_git::ops::continue_operation(repo, state)
        })
    }

    /// A rebase goes on without the commit nothing is left of.
    pub fn drop_emptied(
        &mut self,
        repo: usize,
        cx: &mut Context<Self>,
    ) -> Task<Result<Outcome, GitError>> {
        self.run(repo, tr("Continuing…"), cx, flux_git::ops::drop_emptied)
    }

    /// Aborts the operation in progress.
    pub fn abort_operation(
        &mut self,
        repo: usize,
        cx: &mut Context<Self>,
    ) -> Task<Result<(), GitError>> {
        let state = self.operation(repo).state;
        self.run(repo, tr("Aborting…"), cx, move |repo| {
            flux_git::ops::abort_operation(repo, state)
        })
    }

    /// A rebase skips the commit it stopped on.
    pub fn skip_commit(
        &mut self,
        repo: usize,
        cx: &mut Context<Self>,
    ) -> Task<Result<Outcome, GitError>> {
        self.run(
            repo,
            tr("Skipping the commit…"),
            cx,
            flux_git::ops::skip_commit,
        )
    }
}
