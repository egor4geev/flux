//! Update Project: the current branches from their upstreams, the summary of what came in.

use flux_git::{GitError, UpdateMethod, UpdateResult};
use gpui::{AsyncWindowContext, Context, Entity, WeakEntity, Window};

use crate::base::settings::{self, UpdatePreference};
use crate::git::ui::sync::{UpdateDialog, UpdateSummary};
use crate::git::{GitEvent, GitStore};
use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

/// A notification lists at most this many lines (refs fetched, repositories updated).
const MAX_SUMMARY_LINES: usize = 6;

// --- Update Project ---

/// Update Project for `repos` (`None` — every repository): the method from Settings, or the
/// question the first time.
pub fn update_project(
    workspace: &mut Workspace,
    repos: Option<Vec<usize>>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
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
            let this = cx.weak_entity();
            workspace.toggle_dialog(window, cx, move |_, cx| UpdateDialog::new(this, repos, cx));
            return;
        }
    };
    run_update(workspace, repos, method, window, cx);
}

/// Updates the repositories one after another in the background (each one's progress in the
/// status bar), then tells what came in.
pub(in crate::git::ui::sync) fn run_update(
    workspace: &mut Workspace,
    repos: Vec<usize>,
    method: UpdateMethod,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let git = workspace.git().clone();
    let tasks: Vec<_> = repos
        .iter()
        .map(|&repo| {
            let name = git.read(cx).repo_name(repo);
            (name, git.update(cx, |git, cx| git.update(repo, method, cx)))
        })
        .collect();
    let several = git.read(cx).repos().len() > 1;
    cx.spawn_in(window, async move |this, cx| {
        let mut results = Vec::new();
        for (name, task) in tasks {
            results.push((name, task.await));
        }
        let summary = UpdateSummary::new(&results, several);
        report_update(&this, &git, summary, results, cx);
    })
    .detach();
}

/// "5 files updated in 3 commits".
pub(in crate::git::ui::sync) fn updated_line(files: u32, commits: u32) -> String {
    format!(
        "{} {}",
        trn(files as usize, "{n} file updated", "{n} files updated"),
        trn(commits as usize, "in {n} commit", "in {n} commits")
    )
}

/// Lines of a notification: at most a few, then "and N more".
pub(in crate::git::ui::sync) fn summary_body(lines: &[String]) -> Option<String> {
    if lines.is_empty() {
        return None;
    }
    let mut shown: Vec<String> = lines.iter().take(MAX_SUMMARY_LINES).cloned().collect();
    if lines.len() > MAX_SUMMARY_LINES {
        shown.push(trf("and {0} more", &[&(lines.len() - MAX_SUMMARY_LINES)]));
    }
    Some(shown.join("\n"))
}

fn report_update(
    this: &WeakEntity<Workspace>,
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
    })
    .ok();
    if summary.conflicts {
        show_conflicts(this, cx);
    }
}

/// The Conflicts dialog, after an operation stopped on conflicts.
pub(in crate::git::ui::sync) fn show_conflicts(
    this: &WeakEntity<Workspace>,
    cx: &mut AsyncWindowContext,
) {
    this.update_in(cx, |workspace, window, cx| {
        crate::git::conflicts_dialog::show_conflicts(workspace, window, cx)
    })
    .ok();
}
