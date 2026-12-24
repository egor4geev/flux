//! Update Project: the current branches from their upstreams, the summary of what came in.

use flux_git::{GitError, UpdateMethod, UpdateResult};
use gpui::{App, AsyncWindowContext, Entity, Window};

use crate::model::sync::split_remote_branch;
use crate::ui::failures::ask_again;

use crate::model::sync::UpdateSummary;
use crate::{GitEvent, GitStore};
use flux_base::i18n::{tr, trf};
use flux_base::settings::{self, UpdatePreference};

// --- Update Project ---

/// Update Project for `repos` (`None` — every repository): the method from Settings, or the
/// question the first time via `open_dialog`.
pub fn update_project(
    git: Entity<GitStore>,
    repos: Option<Vec<usize>>,
    open_dialog: impl FnOnce(Vec<usize>, &mut Window, &mut App),
    window: &mut Window,
    cx: &mut App,
) {
    let count = git.read(cx).repos().len();
    if count == 0 {
        let message = tr("No Git repository");
        return git.update(cx, |git, cx| {
            git.report(GitEvent::Message(message.into()), cx)
        });
    }
    let repos = repos.unwrap_or_else(|| (0..count).collect());
    let method = match settings::update_method(cx) {
        UpdatePreference::Merge => UpdateMethod::Merge,
        UpdatePreference::Rebase => UpdateMethod::Rebase,
        UpdatePreference::Ask => {
            open_dialog(repos, window, cx);
            return;
        }
    };
    run_update(git, repos, method, window, cx);
}

/// Updates the repositories one after another in the background (each one's progress in the
/// status bar), then tells what came in.
pub fn run_update(
    git: Entity<GitStore>,
    repos: Vec<usize>,
    method: UpdateMethod,
    window: &mut Window,
    cx: &mut App,
) {
    let tasks: Vec<_> = repos
        .iter()
        .map(|&repo| {
            let name = git.read(cx).repo_name(repo);
            let remote = upstream_remote(git.read(cx), repo);
            let task = git.update(cx, |git, cx| git.update(repo, method, cx));
            (repo, name, remote, task)
        })
        .collect();
    let several = git.read(cx).repos().len() > 1;
    window
        .spawn(cx, async move |cx| {
            let mut results = Vec::new();
            let mut servers = Vec::new();
            for (repo, name, remote, task) in tasks {
                let result = task.await;
                if matches!(&result, Err(err) if !matches!(err, GitError::NoUpstream(_))) {
                    servers.push((repo, remote));
                }
                results.push((name, result));
            }
            let summary = UpdateSummary::new(&results, several);
            report_update(&git, summary, &results, cx);
            // What didn't work out is asked about once, whatever number of repositories it was.
            let failed = results.into_iter().find_map(|(name, result)| match result {
                Err(err) if !matches!(err, GitError::NoUpstream(_)) => Some((name, err)),
                _ => None,
            });
            let Some((name, err)) = failed else {
                return;
            };
            let remote = servers.first().and_then(|(_, remote)| remote.clone());
            let again: Vec<usize> = servers.iter().map(|(repo, _)| *repo).collect();
            let title = match several {
                true => trf("Update of {0} failed", &[&name]),
                false => tr("Update failed").to_string(),
            };
            cx.update(|window, cx| {
                ask_again(
                    &err,
                    remote.as_deref(),
                    &title,
                    window,
                    cx,
                    move |window, cx| run_update(git, again, method, window, cx),
                )
            })
            .ok();
        })
        .detach();
}

/// The server the current branch of a repository updates from.
fn upstream_remote(git: &GitStore, repo: usize) -> Option<String> {
    let upstream = git.repos().get(repo)?.status.branch.upstream.clone()?;
    split_remote_branch(&upstream, &git.refs(repo).remotes).map(|(remote, _)| remote)
}

fn report_update(
    git: &Entity<GitStore>,
    summary: UpdateSummary,
    results: &[(String, Result<UpdateResult, GitError>)],
    cx: &mut AsyncWindowContext,
) {
    let any_ok = results.iter().any(|(_, result)| result.is_ok());
    git.update(cx, |git, cx| {
        if let Some(notification) = summary.notification(any_ok) {
            git.notify(notification, cx);
        }
        if summary.conflicts {
            git.report(GitEvent::ShowConflicts, cx);
        }
    })
    .ok();
}
