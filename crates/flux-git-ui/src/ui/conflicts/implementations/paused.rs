//! An operation that waits with nothing to resolve: what for, and the ways on.

use flux_git::{Pause, RepoState};
use gpui::{App, Entity};

use crate::actions::SkipApplied;
use crate::model::rebase::short;
use crate::{self as git, GitStore};
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;

/// The rebase of `repo` waits: for an amended commit, or for a word about one that nothing is left of.
pub(crate) fn rebase_paused(git: &Entity<GitStore>, repo: usize, pause: Pause, cx: &mut App) {
    let notification = match pause {
        Pause::Edit => {
            // Read now: the store's status comes later.
            let entry = git.read(cx).repos().get(repo);
            let at = entry
                .and_then(|entry| flux_git::operation(&entry.repo).stopped_at)
                .map(|oid| short(&oid).to_string())
                .unwrap_or_default();
            Notification::info(trf("Stopped at {0} for editing", &[&at]))
                .body(tr(
                    "Amend the commit as you need, then continue the rebase.",
                ))
                .action(tr("Continue Rebase"), git::ContinueRepoOperation { repo })
        }
        Pause::Emptied => Notification::warning(tr("The joined commit has no changes left"))
            .body(tr("The commits joined into it undo each other."))
            .action(tr("Drop the Commit"), git::DropEmptiedCommit { repo })
            .action(tr("Keep It Empty"), git::ContinueRepoOperation { repo }),
    };
    let notification = notification.action(tr("Abort Rebase"), git::AbortRepoOperation { repo });
    git.update(cx, |git, cx| git.notify(notification, cx));
}

/// A cherry-pick or a revert came to a commit that changes nothing: `resolved` — its conflicts were
/// resolved so.
pub(crate) fn nothing_to_apply(repo: usize, state: RepoState, resolved: bool) -> Notification {
    let revert = state == RepoState::Reverting;
    let title = match (resolved, revert) {
        (true, _) => tr("The commit has no changes left"),
        (false, true) => tr("Nothing to revert: the changes are not on the branch"),
        (false, false) => tr("Nothing to cherry-pick: the changes are already on the branch"),
    };
    let abort = match revert {
        true => tr("Abort Revert"),
        false => tr("Abort Cherry-Pick"),
    };
    Notification::warning(title)
        .body(tr("Skip this commit, or abort the operation."))
        .action(tr("Skip"), SkipApplied { repo, revert })
        .action(abort, git::AbortRepoOperation { repo })
}
