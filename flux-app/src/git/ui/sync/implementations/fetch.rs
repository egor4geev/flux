//! Fetching every remote, and the lines of its report.

use gpui::{App, Entity, Window};

use crate::base::notifications::Notification;
use crate::git::model::sync::{fetch_lines, summary_body};
use crate::git::{GitEvent, GitStore};
use crate::i18n::{tr, trf};

// --- Fetch ---

/// Fetch of every repository; one notification about what came.
pub fn fetch_all(git: Entity<GitStore>, window: &mut Window, cx: &mut App) {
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
    window
        .spawn(cx, async move |cx| {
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
                            lines.extend(fetch_lines(fetched).into_iter().map(
                                |line| match several {
                                    true => format!("{name}: {line}"),
                                    false => line,
                                },
                            ))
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
