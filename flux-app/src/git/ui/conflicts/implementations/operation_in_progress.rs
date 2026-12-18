//! The operation in progress: its sides, the files from the dialog, continuing,
//! aborting or skipping a commit.

use flux_git::{ConflictKind, Outcome, RepoState};
use gpui::{App, Context, Entity, Window};

use crate::base::dialog::Dialog;
use crate::base::notifications::Notification;
use crate::git::ui::conflicts::{FromDialog, show_conflicts};
use crate::git::{self, GitStore};
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

// --- The operation in progress ---

/// The repository a simple action (Continue, Abort, Skip) acts on: the active file's, if it is in
/// the middle of an operation, otherwise the first one that is; none — a message.
pub(in crate::git::ui::conflicts) fn repo_in_progress(
    workspace: &mut Workspace,
    cx: &mut Context<Workspace>,
) -> Option<usize> {
    let active = workspace.active_path(cx);
    let git = workspace.git().read(cx);
    let in_progress = git.repos_in_progress();
    let repo = active
        .as_deref()
        .and_then(|path| git.repo_index(path))
        .filter(|repo| in_progress.contains(repo))
        .or(in_progress.first().copied());
    if repo.is_none() {
        workspace.show_message(tr("No operation in progress").into(), cx);
    }
    repo
}

/// What the operation in progress is, for the dialog and messages: "Merging feature/x into main",
/// "Rebasing main onto origin/main · 2/5"; an unstash that conflicted — "Unstash conflicts".
pub(crate) fn describe(git: &GitStore, repo: usize) -> String {
    let operation = git.operation(repo);
    let (ours, theirs) = git.conflict_sides(repo);
    match operation.state {
        RepoState::Merging => trf("Merging {0} into {1}", &[&theirs, &ours]),
        RepoState::Rebasing => {
            let branch = operation
                .rebase_branch
                .clone()
                .unwrap_or_else(|| tr("HEAD").to_string());
            let text = trf("Rebasing {0} onto {1}", &[&branch, &ours]);
            match operation.step {
                Some((step, total)) => format!("{text} · {step}/{total}"),
                None => text,
            }
        }
        RepoState::CherryPicking => trf("Cherry-picking {0}", &[&theirs]),
        RepoState::Reverting => trf("Reverting {0}", &[&theirs]),
        RepoState::Normal | RepoState::Bisecting => tr("Unstash conflicts").to_string(),
    }
}

/// How the sides are called in a state: (ours, theirs) for the columns, and the buttons that take
/// them.
pub(crate) fn side_names(state: RepoState) -> [&'static str; 4] {
    match state {
        RepoState::Rebasing => [
            tr("Upstream"),
            tr("Yours"),
            tr("Accept Upstream"),
            tr("Accept Yours"),
        ],
        RepoState::Normal | RepoState::Bisecting => [
            tr("Current"),
            tr("Stash"),
            tr("Accept Current"),
            tr("Accept Stash"),
        ],
        RepoState::Merging | RepoState::CherryPicking | RepoState::Reverting => [
            tr("Yours"),
            tr("Theirs"),
            tr("Accept Yours"),
            tr("Accept Theirs"),
        ],
    }
}

/// What each side did to a conflicted file: (ours, theirs).
pub(crate) fn side_changes(kind: Option<ConflictKind>) -> (&'static str, &'static str) {
    match kind {
        None | Some(ConflictKind::BothModified) => (tr("Modified"), tr("Modified")),
        Some(ConflictKind::BothAdded) => (tr("Added"), tr("Added")),
        Some(ConflictKind::AddedByUs) => (tr("Added"), tr("Modified")),
        Some(ConflictKind::AddedByThem) => (tr("Modified"), tr("Added")),
        Some(ConflictKind::DeletedByUs) => (tr("Deleted"), tr("Modified")),
        Some(ConflictKind::DeletedByThem) => (tr("Modified"), tr("Deleted")),
        Some(ConflictKind::BothDeleted) => (tr("Deleted"), tr("Deleted")),
    }
}

/// Whether the merge tool can take a file: both sides have text (one that deletes it can only be
/// taken whole).
pub(crate) fn mergeable(kind: Option<ConflictKind>) -> bool {
    !matches!(
        kind,
        Some(ConflictKind::DeletedByUs | ConflictKind::DeletedByThem | ConflictKind::BothDeleted)
    )
}

/// Whether the dialog opened the merge tool of `path` (it should come back once the file is
/// resolved); the mark goes either way.
pub(crate) fn opened_from_dialog(path: &std::path::Path, cx: &mut App) -> bool {
    cx.try_global::<FromDialog>().is_some() && cx.global_mut::<FromDialog>().0.remove(path)
}

/// How many conflicts of a repository are left once `resolved` (relative paths) are.
pub(crate) fn remaining_after(
    git: &Entity<GitStore>,
    repo: usize,
    resolved: &[String],
    cx: &App,
) -> usize {
    git.read(cx)
        .conflicts()
        .iter()
        .filter(|change| change.repo == repo && !resolved.contains(&change.relative))
        .count()
}

/// The last conflict of a repository is resolved: a notification with the step that concludes the
/// operation (Commit for a merge, Continue for a rebase…).
pub(crate) fn notify_resolved(git: &Entity<GitStore>, repo: usize, cx: &mut App) {
    let state = git.read(cx).operation(repo).state;
    let several = git.read(cx).repos().len() > 1;
    let mut notification = Notification::success(tr("All conflicts are resolved"));
    if several {
        notification = notification.body(git.read(cx).repo_name(repo));
    }
    notification = match state {
        RepoState::Merging => notification
            .body(tr("Commit to finish the merge"))
            .action(tr("Commit…"), git::Commit),
        RepoState::Rebasing => notification
            .body(tr("Continue the rebase with the next commit"))
            .action(tr("Continue Rebase"), git::ContinueRepoOperation { repo }),
        RepoState::CherryPicking | RepoState::Reverting => notification
            .body(tr("Continue to finish the operation"))
            .action(tr("Continue"), git::ContinueRepoOperation { repo }),
        RepoState::Normal | RepoState::Bisecting => notification
            .body(tr(
                "The stash is kept: drop it in the Stash tab when you no longer need it",
            ))
            .action(tr("Show Stashes"), git::UnstashChanges),
    };
    git.update(cx, |git, cx| git.notify(notification, cx));
}

/// Continue: a merge is concluded by a commit (the commit window, its message prepared by git);
/// conflicts left — the dialog; otherwise `rebase --continue` and the like.
pub fn continue_operation(
    workspace: &mut Workspace,
    repo: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let operation = git.read(cx).operation(repo);
    if operation.state == RepoState::Merging {
        workspace.show_commit_window(true, window, cx);
        return workspace.show_message(tr("Commit to finish the merge").into(), cx);
    }
    if remaining_after(&git, repo, &[], cx) > 0 {
        show_conflicts(workspace, window, cx);
        return workspace.show_message(tr("Resolve the conflicts first").into(), cx);
    }
    if matches!(operation.state, RepoState::Normal | RepoState::Bisecting) {
        return workspace.show_message(tr("No operation in progress").into(), cx);
    }
    let (onto, _) = git.read(cx).conflict_sides(repo);
    let branch = operation.rebase_branch.clone();
    let state = operation.state;
    let task = git.update(cx, |git, cx| git.continue_operation(repo, cx));
    cx.spawn_in(window, async move |this, cx| {
        let result = task.await;
        this.update_in(cx, |this, window, cx| {
            let git = this.git().clone();
            // Without conflicts, a rebase still in progress stopped at the next `edit`.
            let now = git
                .read(cx)
                .repos()
                .get(repo)
                .map(|entry| flux_git::operation(&entry.repo));
            match result {
                Ok(outcome)
                    if outcome != Outcome::Conflicts
                        && state == RepoState::Rebasing
                        && now
                            .as_ref()
                            .is_some_and(|op| op.state == RepoState::Rebasing) =>
                {
                    let at: String = now
                        .and_then(|op| op.stopped_at)
                        .map(|oid| oid.chars().take(8).collect())
                        .unwrap_or_default();
                    let notification =
                        Notification::info(trf("Stopped at {0} for editing", &[&at]))
                            .body(tr(
                                "Amend the commit as you need, then continue the rebase.",
                            ))
                            .action(tr("Continue Rebase"), git::ContinueRepoOperation { repo })
                            .action(tr("Abort Rebase"), git::AbortRepoOperation { repo });
                    git.update(cx, |git, cx| git.notify(notification, cx));
                }
                Ok(Outcome::Conflicts) => {
                    show_conflicts(this, window, cx);
                    stopped_on_conflicts(&git, repo, state, cx);
                }
                Ok(_) => finished(&git, repo, state, branch, onto, cx),
                Err(err) => {
                    let mut notification =
                        Notification::error(tr("Couldn't continue")).body(err.to_string());
                    if state == RepoState::Rebasing {
                        // "Nothing to commit" after taking the upstream's side: the commit is empty.
                        notification =
                            notification.action(tr("Skip Commit"), git::SkipRepoCommit { repo });
                    }
                    if let Some(details) = err.details() {
                        notification = notification.action(
                            tr("Details"),
                            git::ShowGitOutput {
                                title: tr("Couldn't continue").to_string(),
                                output: details.to_string(),
                            },
                        );
                    }
                    git.update(cx, |git, cx| git.notify(notification, cx));
                }
            }
        })
        .ok();
    })
    .detach();
}

/// The operation went on and stopped on conflicts again.
fn stopped_on_conflicts(git: &Entity<GitStore>, repo: usize, state: RepoState, cx: &mut App) {
    let title = match state {
        RepoState::Rebasing => tr("The rebase stopped on conflicts"),
        RepoState::CherryPicking => tr("The cherry-pick stopped on conflicts"),
        RepoState::Reverting => tr("The revert stopped on conflicts"),
        _ => tr("Conflicts"),
    };
    let notification = Notification::warning(title)
        .body(describe(git.read(cx), repo))
        .action(tr("Resolve…"), git::ResolveConflicts)
        .action(tr("Abort"), git::AbortRepoOperation { repo });
    git.update(cx, |git, cx| git.notify(notification, cx));
}

/// Continue or Skip went through: the operation finished — or paused at a step that isn't a
/// conflict (an `edit` of an interactive rebase).
fn finished(
    git: &Entity<GitStore>,
    repo: usize,
    state: RepoState,
    branch: Option<String>,
    onto: String,
    cx: &mut App,
) {
    let still = git
        .read(cx)
        .repos()
        .get(repo)
        .map(|entry| flux_git::operation(&entry.repo).state)
        .unwrap_or_default();
    let notification = if still == state {
        Notification::info(match state {
            RepoState::Rebasing => tr("The rebase paused"),
            _ => tr("The operation paused"),
        })
        .body(describe(git.read(cx), repo))
        .action(tr("Continue"), git::ContinueRepoOperation { repo })
        .action(tr("Abort"), git::AbortRepoOperation { repo })
    } else {
        match state {
            RepoState::Rebasing => {
                let notification = Notification::success(tr("Rebase finished"));
                match branch {
                    Some(branch) => {
                        notification.body(trf("{0} is on top of {1}", &[&branch, &onto]))
                    }
                    None => notification,
                }
            }
            RepoState::CherryPicking => Notification::success(tr("Cherry-pick finished")),
            RepoState::Reverting => Notification::success(tr("Revert finished")),
            _ => Notification::success(tr("Done")),
        }
    };
    git.update(cx, |git, cx| git.notify(notification, cx));
}

/// Abort, after a question: the branch and the working tree go back to where they were.
pub fn abort_operation(
    workspace: &mut Workspace,
    repo: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let state = git.read(cx).operation(repo).state;
    let (question, detail, done) = match state {
        RepoState::Merging => (
            tr("Abort the merge?"),
            tr(
                "The branch and the working tree go back to where they were before the merge; local changes stashed for it come back.",
            ),
            tr("Merge aborted"),
        ),
        RepoState::Rebasing => (
            tr("Abort the rebase?"),
            tr(
                "The branch goes back to where it was before the rebase; local changes stashed for it come back.",
            ),
            tr("Rebase aborted"),
        ),
        RepoState::CherryPicking => (
            tr("Abort the cherry-pick?"),
            tr("The branch and the working tree go back to where they were before it."),
            tr("Cherry-pick aborted"),
        ),
        RepoState::Reverting => (
            tr("Abort the revert?"),
            tr("The branch and the working tree go back to where they were before it."),
            tr("Revert aborted"),
        ),
        RepoState::Normal | RepoState::Bisecting => {
            return workspace.show_message(tr("No operation in progress").into(), cx);
        }
    };
    let detail = format!("{}\n\n{detail}", describe(git.read(cx), repo));
    let answer = Dialog::warning(question)
        .message(detail)
        .danger(tr("Abort"))
        .cancel(tr("Cancel"))
        .show(window, cx);
    cx.spawn_in(window, async move |this, cx| {
        if answer.await != Some(0) {
            return;
        }
        let Ok(task) = this.update(cx, |this, cx| {
            this.git()
                .update(cx, |git, cx| git.abort_operation(repo, cx))
        }) else {
            return;
        };
        let result = task.await;
        git.update(cx, |git, cx| match result {
            Ok(()) => git.notify(Notification::info(done), cx),
            Err(err) => git.notify_error(tr("Couldn't abort"), &err, cx),
        })
        .ok();
    })
    .detach();
}

/// Skip Commit (a rebase), after a question: the commit that stopped is left out.
pub fn skip_commit(
    workspace: &mut Workspace,
    repo: usize,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let operation = git.read(cx).operation(repo);
    if operation.state != RepoState::Rebasing {
        return workspace.show_message(tr("Only a rebase can skip a commit").into(), cx);
    }
    let commit = operation
        .stopped_at
        .as_deref()
        .map(|oid| oid.chars().take(7).collect::<String>())
        .unwrap_or_default();
    let answer = Dialog::warning(trf("Skip the commit {0}?", &[&commit]))
        .message(tr("Its changes are left out of the rebased branch."))
        .danger(tr("Skip"))
        .cancel(tr("Cancel"))
        .show(window, cx);
    let (onto, _) = git.read(cx).conflict_sides(repo);
    let branch = operation.rebase_branch.clone();
    cx.spawn_in(window, async move |this, cx| {
        if answer.await != Some(0) {
            return;
        }
        let Ok(task) = this.update(cx, |this, cx| {
            this.git().update(cx, |git, cx| git.skip_commit(repo, cx))
        }) else {
            return;
        };
        let result = task.await;
        this.update_in(cx, |this, window, cx| {
            let git = this.git().clone();
            match result {
                Ok(Outcome::Conflicts) => {
                    show_conflicts(this, window, cx);
                    stopped_on_conflicts(&git, repo, RepoState::Rebasing, cx);
                }
                Ok(_) => finished(&git, repo, RepoState::Rebasing, branch, onto, cx),
                Err(err) => git.update(cx, |git, cx| {
                    git.notify_error(tr("Couldn't skip the commit"), &err, cx)
                }),
            }
        })
        .ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sides_are_named_by_what_they_are() {
        assert_eq!(side_names(RepoState::Merging)[..2], ["Yours", "Theirs"]);
        // In a rebase git's "ours" is the upstream, "theirs" the commit being replayed.
        assert_eq!(side_names(RepoState::Rebasing)[..2], ["Upstream", "Yours"]);
        assert_eq!(side_names(RepoState::Normal)[..2], ["Current", "Stash"]);
        assert_eq!(
            side_changes(Some(ConflictKind::DeletedByThem)),
            ("Modified", "Deleted")
        );
        assert_eq!(side_changes(None), ("Modified", "Modified"));
    }

    #[test]
    fn only_files_both_sides_have_go_to_the_merge_tool() {
        assert!(mergeable(Some(ConflictKind::BothModified)));
        assert!(mergeable(Some(ConflictKind::BothAdded)));
        assert!(mergeable(None));
        assert!(!mergeable(Some(ConflictKind::DeletedByUs)));
        assert!(!mergeable(Some(ConflictKind::DeletedByThem)));
        assert!(!mergeable(Some(ConflictKind::BothDeleted)));
    }
}
