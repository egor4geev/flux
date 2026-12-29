//! Running a commit in the background.

use std::path::PathBuf;

use gpui::Task;
use gpui::prelude::*;

use crate::GitEvent;
use crate::model::commit::panel::{Included, commit_requests, partial_content};
use crate::ui::commit::panel::CommitPanel;
use flux_base::i18n::tr;

/// Saves the documents, computes the partial contents, and commits each repository. `Ok` — how
/// many files went in and the message's first line.
#[allow(clippy::too_many_arguments)]
pub(in crate::ui::commit::panel) async fn run_commit(
    this: &gpui::WeakEntity<CommitPanel>,
    included: Vec<Included>,
    merging: Vec<usize>,
    saves: Vec<Task<bool>>,
    bases: Vec<(PathBuf, Task<Option<std::sync::Arc<str>>>)>,
    message: String,
    amend: bool,
    cx: &mut gpui::AsyncWindowContext,
) -> Result<(usize, String), GitEvent> {
    for save in saves {
        if !save.await {
            return Err(GitEvent::Message(
                tr("Commit canceled: a document couldn't be saved").into(),
            ));
        }
    }
    // The checked changes of partly checked files, applied to their HEAD versions.
    let mut partial: Vec<(PathBuf, String)> = Vec::new();
    for (path, base) in bases {
        let base = base.await.unwrap_or_default();
        let read = path.clone();
        let current = cx
            .background_spawn(async move { std::fs::read_to_string(&read) })
            .await
            .map_err(|err| GitEvent::Message(err.to_string().into()))?;
        let content = this
            .update(cx, |this, cx| {
                let git = this.git.read(cx);
                partial_content(&base, &current, |hunk| git.is_hunk_included(&path, hunk))
            })
            .map_err(|_| GitEvent::Message(tr("Commit canceled").into()))?;
        partial.push((path, content));
    }
    let count = included.len();
    let requests = commit_requests(&included, &partial, merging, message, amend);
    let tasks = this
        .update(cx, |this, cx| {
            requests
                .into_iter()
                .map(|(repo, request)| this.git.update(cx, |git, cx| git.commit(repo, request, cx)))
                .collect::<Vec<_>>()
        })
        .map_err(|_| GitEvent::Message(tr("Commit canceled").into()))?;
    let mut summary = String::new();
    for task in tasks {
        match task.await {
            Ok(result) => {
                flux_base::telemetry::record(flux_base::telemetry::Metric::GitCommit);
                flux_base::telemetry::record(flux_base::telemetry::Metric::FirstCommitMade);
                summary = result.summary
            }
            Err(err) => {
                let title = tr("Commit failed");
                let notification =
                    crate::error_notification(title, &err.to_string(), err.details());
                return Err(GitEvent::Notify(notification));
            }
        }
    }
    Ok((count, summary))
}
