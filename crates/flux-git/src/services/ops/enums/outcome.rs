use crate::services::ops::Pause;

/// How an operation that may stop on conflicts ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Nothing to do: already up to date.
    UpToDate,
    /// The branch moved forward without a merge commit.
    FastForward,
    /// Done: a merge commit made, a branch rebased, a stash applied, an operation finished.
    Done,
    /// Stopped on conflicts: the repository is in the middle of the operation (merge, rebase,
    /// cherry-pick) or, after an unstash, has conflicted files.
    Conflicts,
    /// A rebase waits with nothing to resolve.
    Paused(Pause),
}
