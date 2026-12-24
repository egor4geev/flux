//! Checkout of a branch, a remote branch or a revision, smart checkout when changes are in the way.

use flux_git::{FileStatus, GitError, MergeHow, Outcome, RefKind};
use gpui::{App, Entity, Window};

use crate::model::branches::dialogs::{in_the_way, short};
use crate::ui::branches::dialogs::{
    DECLINED, Done, Integration, Then, integrate, local_name, notify, notify_error, rebase, titled,
};
use crate::ui::rows;
use crate::{self as git, CheckoutDone, CheckoutMode, CheckoutTarget, GitEvent, GitStore};
use flux_base::dialog::Dialog;
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;
use flux_base::theme::Theme;

// --- Checkout ---

/// Checks out `name` of `kind` in a repository (the branches popup, a notification): a local
/// branch; a remote one — as the local branch of the same name (moved forward when it only lags
/// behind), or as a new branch tracking it; a tag — detached.
pub fn checkout_ref(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    kind: RefKind,
    window: &mut Window,
    cx: &mut App,
) {
    match kind {
        RefKind::Local => {
            {
                let store = git.read(cx);
                if store.current_branch(repo).as_deref() == Some(name.as_str()) {
                    let title = titled(store, repo, trf("Already on '{0}'", &[&name]));
                    return notify(&git, Notification::info(title), cx);
                }
            }
            run_checkout(
                git,
                repo,
                CheckoutTarget::Local(name),
                CheckoutMode::Normal,
                Then::Report,
                Done::none(),
                window,
                cx,
            )
        }
        RefKind::Remote => checkout_remote(git, repo, name, None, window, cx),
        RefKind::Tag => {
            let oid = git
                .read(cx)
                .refs(repo)
                .tags
                .iter()
                .find(|tag| tag.name == name)
                .map(|tag| tag.oid.clone())
                .unwrap_or_default();
            run_checkout(
                git,
                repo,
                CheckoutTarget::Revision(name),
                CheckoutMode::Normal,
                Then::Detached(oid),
                Done::none(),
                window,
                cx,
            )
        }
    }
}

/// Checkout of a remote branch, then a rebase onto `rebase_onto` if given.
pub(in crate::ui::branches::dialogs) fn checkout_remote(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    rebase_onto: Option<String>,
    window: &mut Window,
    cx: &mut App,
) {
    let (local, existing) = {
        let store = git.read(cx);
        let local = local_name(store, repo, &name);
        let existing = store.refs(repo).local(&local).cloned();
        (local, existing)
    };
    let then = |update: bool| match (&rebase_onto, update) {
        (Some(onto), _) => Then::Rebase(onto.clone()),
        (None, true) => Then::Update(name.clone()),
        (None, false) => Then::Report,
    };
    match existing {
        Some(branch) if branch.current => match rebase_onto {
            Some(onto) => rebase(git, repo, onto, window, cx),
            None => {
                let title = titled(git.read(cx), repo, trf("Already on '{0}'", &[&local]));
                notify(&git, Notification::info(title), cx)
            }
        },
        // The branch exists: it is checked out, and moved forward when it tracks this remote
        // branch and only lags behind it ("Checkout and Update").
        Some(branch) => {
            let update = branch.upstream.as_deref() == Some(name.as_str())
                && branch.behind > 0
                && branch.ahead == 0;
            run_checkout(
                git,
                repo,
                CheckoutTarget::Local(local),
                CheckoutMode::Normal,
                then(update),
                Done::none(),
                window,
                cx,
            )
        }
        None => run_checkout(
            git,
            repo,
            CheckoutTarget::Remote {
                remote_branch: name.clone(),
                local,
            },
            CheckoutMode::Normal,
            then(false),
            Done::none(),
            window,
            cx,
        ),
    }
}

/// Checks out a commit (the log's Checkout Revision): HEAD is detached there, as a notification
/// tells; local changes in the way — the Smart Checkout question.
pub fn checkout_detached(
    git: Entity<GitStore>,
    repo: usize,
    oid: String,
    window: &mut Window,
    cx: &mut App,
) {
    run_checkout(
        git,
        repo,
        CheckoutTarget::Revision(oid.clone()),
        CheckoutMode::Normal,
        Then::Detached(oid),
        Done::none(),
        window,
        cx,
    )
}

#[allow(clippy::too_many_arguments)]
pub(in crate::ui::branches::dialogs) fn run_checkout(
    git: Entity<GitStore>,
    repo: usize,
    target: CheckoutTarget,
    mode: CheckoutMode,
    then: Then,
    done: Done,
    window: &mut Window,
    cx: &mut App,
) {
    let task = git.update(cx, |git, cx| git.checkout(repo, target.clone(), mode, cx));
    window
        .spawn(cx, async move |cx| {
            let result = task.await;
            cx.update(|window, cx| match result {
                Ok(checkout) => checked_out(git, repo, target, checkout, then, done, window, cx),
                Err(err) => checkout_failed(git, repo, target, mode, then, err, done, window, cx),
            })
            .ok();
        })
        .detach();
}

#[allow(clippy::too_many_arguments)]
fn checkout_failed(
    git: Entity<GitStore>,
    repo: usize,
    target: CheckoutTarget,
    mode: CheckoutMode,
    then: Then,
    error: GitError,
    done: Done,
    window: &mut Window,
    cx: &mut App,
) {
    // Nobody is at the computer: nothing is asked, and nothing changed.
    if done.quiet
        && let Some(why) = in_the_way(&error, target.name())
    {
        return done.finish(Err(why));
    }
    if let Some(blocked) = flux_git::blocked_by(&error) {
        if !blocked.local.is_empty() && mode == CheckoutMode::Normal {
            return ask_smart_checkout(git, repo, target, blocked.local, then, done, window, cx);
        }
        if !blocked.untracked.is_empty() {
            done.finish(Err("Untracked files would be overwritten".into()));
            return untracked_in_the_way(&blocked.untracked, window, cx);
        }
    }
    notify_error(&git, repo, tr("Checkout failed"), &error, cx);
    done.finish(Err(error.to_string()));
}

/// JetBrains' "Git Checkout Problem": the files whose changes are in the way, and what to do.
#[allow(clippy::too_many_arguments)]
fn ask_smart_checkout(
    git: Entity<GitStore>,
    repo: usize,
    target: CheckoutTarget,
    files: Vec<String>,
    then: Then,
    done: Done,
    window: &mut Window,
    cx: &mut App,
) {
    let ui = Theme::ui(cx);
    let changes = git.read(cx).changes();
    let files: Vec<_> = files
        .iter()
        .map(|path| {
            let mut changes = changes.iter();
            let change = changes.find(|change| change.repo == repo && change.relative == *path);
            let status = change.map_or(FileStatus::Modified, |change| change.status);
            rows::dialog_file(path, status, ui)
        })
        .collect();
    let answer = Dialog::warning(trf("Check out “{0}”?", &[&target.name()]))
    .message(tr(
        "The checkout would overwrite local changes: Flux can put them aside and bring them back after it.",
    ))
    .files(files)
    .primary(tr("Smart Checkout"))
    .danger(tr("Force Checkout"))
    .cancel(tr("Don’t Checkout"))
    .show(window, cx);
    window
        .spawn(cx, async move |cx| {
            let mode = match answer.await {
                Some(0) => CheckoutMode::Smart,
                Some(1) => CheckoutMode::Force,
                _ => return done.finish(Err(DECLINED.into())),
            };
            cx.update(|window, cx| run_checkout(git, repo, target, mode, then, done, window, cx))
                .ok();
        })
        .detach();
}

/// Untracked files that a checkout or a merge would overwrite: git won't, and neither will Flux.
pub(in crate::ui::branches::dialogs) fn untracked_in_the_way(
    files: &[String],
    window: &mut Window,
    cx: &mut App,
) {
    let ui = Theme::ui(cx);
    // The answer doesn't matter: the dialog only tells.
    drop(
        Dialog::warning(tr("Untracked files would be overwritten"))
            .message(tr("Move or delete them, then try again."))
            .files(
                files
                    .iter()
                    .map(|path| rows::dialog_file(path, FileStatus::Untracked, ui)),
            )
            .primary(tr("OK"))
            .show(window, cx),
    );
}

#[allow(clippy::too_many_arguments)]
fn checked_out(
    git: Entity<GitStore>,
    repo: usize,
    target: CheckoutTarget,
    checkout: CheckoutDone,
    then: Then,
    done: Done,
    window: &mut Window,
    cx: &mut App,
) {
    // The branch is checked out: what follows (an update, a rebase, restored changes) is told in
    // its own way.
    done.finish(Ok(()));
    let name = match &target {
        CheckoutTarget::Local(name) | CheckoutTarget::Revision(name) => name.clone(),
        CheckoutTarget::Remote { local, .. } => local.clone(),
    };
    // The stashed changes of a smart checkout came back: cleanly, or with conflicts (they wait to be
    // resolved; the stash stays — git doesn't drop it — until the user drops it). With conflicts in
    // the working tree, a follow-up merge or rebase can't run: the conflicts come first.
    let unstash = checkout.unstash;
    let conflicted = matches!(unstash, Some((Outcome::Conflicts, _)));
    let restored = matches!(unstash, Some((outcome, _)) if outcome != Outcome::Conflicts);
    match then {
        Then::Update(remote) if !conflicted => {
            let task = git.update(cx, |git, cx| {
                git.merge(repo, remote.clone(), MergeHow::Auto, cx)
            });
            let kind = Integration::Update { name, from: remote };
            return integrate(git, task, repo, kind, window, cx);
        }
        Then::Rebase(onto) if !conflicted => {
            let task = git.update(cx, |git, cx| git.rebase(repo, &onto, None, cx));
            let kind = Integration::Rebase { branch: name, onto };
            return integrate(git, task, repo, kind, window, cx);
        }
        Then::Detached(oid) => {
            let at = if oid.is_empty() {
                name.clone()
            } else {
                short(&oid)
            };
            let title = titled(git.read(cx), repo, trf("HEAD is detached at {0}", &[&at]));
            let notification = Notification::warning(title)
                .body(tr(
                    "Commits made here belong to no branch: create one to keep them.",
                ))
                .action(
                    tr("New Branch…"),
                    git::NewBranchFrom {
                        repo,
                        start: "HEAD".into(),
                    },
                )
                .transient();
            notify(&git, notification, cx);
        }
        _ => {
            let title = titled(git.read(cx), repo, trf("Checked out '{0}'", &[&name]));
            let mut notification = Notification::success(title);
            if restored {
                notification = notification.body(tr("Local changes were stashed and restored"));
            }
            notify(&git, notification, cx);
        }
    }
    if let Some((Outcome::Conflicts, oid)) = unstash {
        git.update(cx, |git, cx| git.report(GitEvent::ShowConflicts, cx));
        let title = titled(
            git.read(cx),
            repo,
            tr("Local changes restored with conflicts").into(),
        );
        let notification = Notification::warning(title)
            .body(tr(
                "The stash is kept: drop it once the conflicts are resolved.",
            ))
            .action(tr("Resolve…"), git::ResolveConflicts)
            .action(tr("Drop Stash"), git::DropStash { repo, oid });
        notify(&git, notification, cx);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A plugin's quiet checkout against real git: changes that conflict make `checkout -b` and
    /// `checkout` fail with a sentence and change nothing; untracked files in the way the same;
    /// changes that don't conflict come along.
    #[test]
    fn a_quiet_checkout_fails_on_changes_in_the_way_and_changes_nothing() {
        let dir = std::env::temp_dir().join(format!("flux-quiet-checkout-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            std::process::Command::new("git")
                .arg("-C")
                .arg(&dir)
                .args(["-c", "user.name=t", "-c", "user.email=t@t"])
                .args(args)
                .output()
                .unwrap()
        };
        git(&["init", "-q", "-b", "main"]);
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        std::fs::write(dir.join("b.txt"), "b\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "first"]);
        git(&["checkout", "-q", "-b", "feature"]);
        std::fs::write(dir.join("a.txt"), "one\nfeature\n").unwrap();
        std::fs::write(dir.join("new.txt"), "tracked on feature\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-q", "-m", "feature"]);
        git(&["checkout", "-q", "main"]);
        let repo = flux_git::Repo::discover(&dir).unwrap();

        // A change of a.txt conflicts with `feature`'s.
        std::fs::write(dir.join("a.txt"), "one\nmine\n").unwrap();
        let error = flux_git::branch::create_branch(&repo, "TRACK-1-fix", "feature", true, false)
            .unwrap_err();
        assert_eq!(
            in_the_way(&error, "TRACK-1-fix").as_deref(),
            Some("Local changes are in the way of checking out 'TRACK-1-fix'")
        );
        let error = flux_git::branch::checkout(&repo, "feature", false).unwrap_err();
        assert_eq!(
            in_the_way(&error, "feature").as_deref(),
            Some("Local changes are in the way of checking out 'feature'")
        );
        // Nothing changed: no new branch, still on main, the change kept.
        assert!(
            !git(&["rev-parse", "--verify", "-q", "TRACK-1-fix"])
                .status
                .success()
        );
        let head = git(&["symbolic-ref", "--short", "HEAD"]);
        assert_eq!(String::from_utf8_lossy(&head.stdout).trim(), "main");
        assert_eq!(
            std::fs::read_to_string(dir.join("a.txt")).unwrap(),
            "one\nmine\n"
        );

        // An untracked file `feature` tracks is in the way too.
        git(&["checkout", "-q", "--", "a.txt"]);
        std::fs::write(dir.join("new.txt"), "mine, untracked\n").unwrap();
        let error = flux_git::branch::checkout(&repo, "feature", false).unwrap_err();
        assert_eq!(
            in_the_way(&error, "feature").as_deref(),
            Some("Untracked files are in the way of checking out 'feature'")
        );
        std::fs::remove_file(dir.join("new.txt")).unwrap();

        // A change that doesn't conflict comes along.
        std::fs::write(dir.join("b.txt"), "b, mine\n").unwrap();
        flux_git::branch::checkout(&repo, "feature", false).unwrap();
        assert_eq!(
            std::fs::read_to_string(dir.join("b.txt")).unwrap(),
            "b, mine\n"
        );
        std::fs::remove_dir_all(&dir).ok();
    }
}
