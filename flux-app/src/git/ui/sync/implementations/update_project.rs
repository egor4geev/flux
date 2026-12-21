//! Update Project: the current branches from their upstreams, the summary of what came in.

use flux_git::{GitError, UpdateMethod, UpdateResult};
use gpui::{App, AsyncWindowContext, Entity, Window};

use crate::base::settings::{self, UpdatePreference};
use crate::git::model::sync::UpdateSummary;
use crate::git::{GitEvent, GitStore};
use crate::i18n::{tr, trf};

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
            (name, git.update(cx, |git, cx| git.update(repo, method, cx)))
        })
        .collect();
    let several = git.read(cx).repos().len() > 1;
    window
        .spawn(cx, async move |cx| {
            let mut results = Vec::new();
            for (name, task) in tasks {
                results.push((name, task.await));
            }
            let summary = UpdateSummary::new(&results, several);
            report_update(&git, summary, results, cx);
        })
        .detach();
}

fn report_update(
    git: &Entity<GitStore>,
    summary: UpdateSummary,
    results: Vec<(String, Result<UpdateResult, GitError>)>,
    cx: &mut AsyncWindowContext,
) {
    let several = results.len() > 1;
    let any_ok = results.iter().any(|(_, result)| result.is_ok());
    git.update(cx, |git, cx| {
        for (name, result) in &results {
            if let Err(err) = result
                && !matches!(err, GitError::NoUpstream(_))
            {
                let title = match several {
                    true => trf("Update of {0} failed", &[name]),
                    false => tr("Update failed").to_string(),
                };
                git.notify_error(&title, err, cx);
            }
        }
        if let Some(notification) = summary.notification(any_ok) {
            git.notify(notification, cx);
        }
        if summary.conflicts {
            git.report(GitEvent::ShowConflicts, cx);
        }
    })
    .ok();
}
