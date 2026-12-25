//! Fetching every remote, and the lines of its report.

use gpui::{App, Entity, Window};

use crate::model::sync::{fetch_lines, summary_body};
use crate::ui::failures::ask_again;
use crate::{GitEvent, GitStore};
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;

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
                    // What failed is asked about below.
                    let Ok(fetched) = result else {
                        continue;
                    };
                    lines.extend(fetch_lines(fetched).into_iter().map(|line| match several {
                        true => format!("{name}: {line}"),
                        false => line,
                    }));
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
            let failed = results
                .into_iter()
                .enumerate()
                .find_map(|(repo, (name, result))| Some((repo, name, result.err()?)));
            let Some((repo, name, err)) = failed else {
                return;
            };
            let title = match several {
                true => trf("Fetch of {0} failed", &[&name]),
                false => tr("Fetch failed").to_string(),
            };
            cx.update(|window, cx| {
                // With one server it is clear which one it was.
                let refs = git.read(cx).refs(repo);
                let remote = match refs.remotes.as_slice() {
                    [remote] => Some(remote.as_str()),
                    _ => None,
                };
                ask_again(&err, remote, &title, window, cx, |window, cx| {
                    fetch_all(git, window, cx)
                })
            })
            .ok();
        })
        .detach();
}
