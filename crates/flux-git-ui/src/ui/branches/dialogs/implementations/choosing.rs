//! What comes before the Merge and the Rebase windows: the commits they are about are read first, and a branch with
//! nothing new says so instead of a window.

use flux_git::CommitInfo;
use gpui::{App, Entity, Window};

use crate::GitStore;
use crate::ui::branches::dialogs::{current_label, notify, notify_error, titled};
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;

/// "Merge '…' into the current branch": `open` gets the current branch and how many commits come in.
pub fn choose_merge(
    git: Entity<GitStore>,
    repo: usize,
    name: String,
    open: impl FnOnce(String, usize, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let into = current_label(git.read(cx), repo);
    read_both(
        git,
        repo,
        name.clone(),
        window,
        cx,
        move |git, theirs, _, window, cx| {
            if theirs.is_empty() {
                let body = trf("'{0}' already has everything from '{1}'", &[&into, &name]);
                return up_to_date(&git, repo, body, cx);
            }
            open(into, theirs.len(), window, cx)
        },
    );
}

/// "Rebase the current branch onto '…'": `open` gets the current branch and its own commits, newest first.
pub fn choose_rebase(
    git: Entity<GitStore>,
    repo: usize,
    onto: String,
    open: impl FnOnce(String, Vec<CommitInfo>, &mut Window, &mut App) + 'static,
    window: &mut Window,
    cx: &mut App,
) {
    let branch = current_label(git.read(cx), repo);
    read_both(
        git,
        repo,
        onto.clone(),
        window,
        cx,
        move |git, theirs, ours, window, cx| {
            if theirs.is_empty() {
                let body = trf("'{0}' is already based on '{1}'", &[&branch, &onto]);
                return up_to_date(&git, repo, body, cx);
            }
            open(branch, ours, window, cx)
        },
    );
}

fn up_to_date(git: &Entity<GitStore>, repo: usize, body: String, cx: &mut App) {
    let title = titled(git.read(cx), repo, tr("Already up to date").to_string());
    notify(git, Notification::info(title).body(body), cx);
}

/// The commits of `other` that HEAD doesn't have, and the other way round.
fn read_both(
    git: Entity<GitStore>,
    repo: usize,
    other: String,
    window: &mut Window,
    cx: &mut App,
    done: impl FnOnce(Entity<GitStore>, Vec<CommitInfo>, Vec<CommitInfo>, &mut Window, &mut App)
    + 'static,
) {
    let read = git.update(cx, |git, cx| git.compare_commits(repo, &other, "HEAD", cx));
    window
        .spawn(cx, async move |cx| {
            let result = read.await;
            cx.update(|window, cx| match result {
                Ok((theirs, ours)) => done(git, theirs, ours, window, cx),
                Err(error) => notify_error(&git, repo, tr("Couldn't read the commits"), &error, cx),
            })
            .ok();
        })
        .detach();
}
