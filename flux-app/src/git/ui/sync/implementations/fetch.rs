//! Fetching every remote, and the lines of its report.

use flux_git::FetchResult;
use gpui::{Context, Window};

use crate::base::notifications::Notification;
use crate::git::GitEvent;
use crate::git::ui::sync::summary_body;
use crate::i18n::{tr, trf, trn};
use crate::workspace::Workspace;

// --- Fetch ---

/// Fetch of every repository; one notification about what came.
pub(in crate::git::ui::sync) fn fetch_all(
    workspace: &mut Workspace,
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
    let tasks: Vec<_> = (0..count)
        .map(|repo| {
            let name = git.read(cx).repo_name(repo);
            (name, git.update(cx, |git, cx| git.fetch(repo, cx)))
        })
        .collect();
    cx.spawn_in(window, async move |_, cx| {
        let mut results = Vec::new();
        for (name, task) in tasks {
            results.push((name, task.await));
        }
        let several = results.len() > 1;
        git.update(cx, |git, cx| {
            let mut lines = Vec::new();
            for (name, result) in &results {
                match result {
                    Ok(fetched) => {
                        lines.extend(fetch_lines(fetched).into_iter().map(|line| match several {
                            true => format!("{name}: {line}"),
                            false => line,
                        }))
                    }
                    Err(err) => {
                        let title = match several {
                            true => trf("Fetch of {0} failed", &[name]),
                            false => tr("Fetch failed").to_string(),
                        };
                        git.notify_error(&title, err, cx)
                    }
                }
            }
            let any_ok = results.iter().any(|(_, result)| result.is_ok());
            if let Some(body) = summary_body(&lines) {
                git.notify(Notification::success(tr("Fetched")).body(body), cx);
            } else if any_ok {
                git.notify(
                    Notification::info(tr("Fetch: nothing new on the remotes")),
                    cx,
                );
            }
        })
        .ok();
    })
    .detach();
}

/// What a fetch brought, line by line: "origin/main: +3", "new: origin/feature/y", "gone:
/// origin/old".
fn fetch_lines(fetched: &FetchResult) -> Vec<String> {
    let mut lines: Vec<String> = fetched
        .updated
        .iter()
        .map(|(branch, count)| {
            format!(
                "{branch}: {}",
                trn(*count as usize, "{n} new commit", "{n} new commits")
            )
        })
        .collect();
    lines.extend(
        fetched
            .new_branches
            .iter()
            .map(|branch| trf("new branch {0}", &[branch])),
    );
    lines.extend(
        fetched
            .pruned
            .iter()
            .map(|branch| trf("{0} is gone", &[branch])),
    );
    lines
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fetch_results_become_lines() {
        let fetched = FetchResult {
            updated: vec![("origin/main".into(), 3)],
            new_branches: vec!["origin/feature/y".into()],
            pruned: vec!["origin/old".into()],
        };
        assert_eq!(
            fetch_lines(&fetched),
            vec![
                "origin/main: 3 new commits",
                "new branch origin/feature/y",
                "origin/old is gone",
            ]
        );
        assert!(fetch_lines(&FetchResult::default()).is_empty());
        let many: Vec<String> = (0..9).map(|n| n.to_string()).collect();
        assert!(summary_body(&many).unwrap().ends_with("and 3 more"));
    }
}
