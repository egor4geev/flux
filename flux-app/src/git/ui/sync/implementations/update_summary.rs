use flux_git::{GitError, Outcome, UpdateResult};

use crate::base::notifications::Notification;
use crate::git;
use crate::git::ui::sync::{UpdateSummary, summary_body, updated_line};
use crate::i18n::{tr, trf};

impl UpdateSummary {
    pub(in crate::git::ui::sync) fn new(
        results: &[(String, Result<UpdateResult, GitError>)],
        several: bool,
    ) -> Self {
        let mut summary = UpdateSummary::default();
        for (name, result) in results {
            let line = match result {
                Ok(result) if result.outcome == Outcome::Conflicts => {
                    summary.conflicts = true;
                    several.then(|| tr("stopped on conflicts").to_string())
                }
                Ok(result) if result.outcome == Outcome::UpToDate || result.commits == 0 => {
                    several.then(|| tr("up to date").to_string())
                }
                Ok(result) => {
                    summary.updated = true;
                    Some(updated_line(result.files, result.commits))
                }
                Err(GitError::NoUpstream(branch)) => {
                    summary.no_upstream.push(branch.clone());
                    Some(match several {
                        true => trf("no tracked branch for {0}", &[branch]),
                        false => trf("No tracked branch for {0}", &[branch]),
                    })
                }
                // Errors get notifications of their own.
                Err(_) => None,
            };
            if let Some(line) = line {
                summary.lines.push(match several {
                    true => format!("{name}: {line}"),
                    false => line,
                });
            }
        }
        summary
    }

    /// The notification, or none (only errors happened: they are reported one by one).
    pub(in crate::git::ui::sync) fn notification(&self, any_ok: bool) -> Option<Notification> {
        let body = summary_body(&self.lines);
        if self.conflicts {
            let hint = tr("Resolve the conflicts, then commit or continue");
            let body = match body {
                Some(lines) => format!("{lines}\n{hint}"),
                None => hint.to_string(),
            };
            return Some(
                Notification::warning(tr("Update stopped on conflicts"))
                    .body(body)
                    .action(tr("Resolve…"), git::ResolveConflicts)
                    .action(tr("Abort"), git::AbortOperation),
            );
        }
        if self.updated {
            let mut notification = Notification::success(tr("Project updated"));
            if let Some(body) = body {
                notification = notification.body(body);
            }
            return Some(notification);
        }
        if !self.no_upstream.is_empty() {
            return Some(
                Notification::warning(tr("Nothing to update from"))
                    .body(trf(
                        "{0} — push the branch first, or set its upstream (git branch --set-upstream-to).",
                        &[&body.unwrap_or_default()],
                    ))
                    .transient(),
            );
        }
        any_ok.then(|| Notification::info(tr("All files are up to date")))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn result(outcome: Outcome, commits: u32, files: u32) -> Result<UpdateResult, GitError> {
        Ok(UpdateResult {
            outcome,
            branch: "main".into(),
            upstream: "origin/main".into(),
            commits,
            files,
        })
    }

    #[test]
    fn update_summaries_say_what_came_in() {
        let one = |result| UpdateSummary::new(&[("flux".to_string(), result)], false);
        let updated = one(result(Outcome::Done, 3, 5));
        assert!(updated.updated && !updated.conflicts);
        assert_eq!(updated.lines, vec!["5 files updated in 3 commits"]);
        let up_to_date = one(result(Outcome::UpToDate, 0, 0));
        assert!(up_to_date.lines.is_empty());
        assert_eq!(
            up_to_date
                .notification(true)
                .map(|notification| notification.title.to_string()),
            Some("All files are up to date".to_string())
        );
        let conflicts = one(result(Outcome::Conflicts, 2, 1));
        assert!(conflicts.conflicts && conflicts.lines.is_empty());
        let notification = conflicts.notification(true).unwrap();
        assert_eq!(notification.actions.len(), 2);
        assert_eq!(
            notification.body.as_ref().map(|body| body.to_string()),
            Some("Resolve the conflicts, then commit or continue".to_string())
        );
        let no_upstream = one(Err(GitError::NoUpstream("main".into())));
        assert_eq!(no_upstream.no_upstream, vec!["main".to_string()]);
        assert_eq!(no_upstream.lines, vec!["No tracked branch for main"]);
        // Only an error: the error has its own notification.
        let failed = one(Err(GitError::Canceled));
        assert!(failed.notification(false).is_none());
    }

    #[test]
    fn several_repositories_are_named() {
        let summary = UpdateSummary::new(
            &[
                ("app".to_string(), result(Outcome::FastForward, 1, 1)),
                ("lib".to_string(), result(Outcome::UpToDate, 0, 0)),
            ],
            true,
        );
        assert_eq!(
            summary.lines,
            vec!["app: 1 file updated in 1 commit", "lib: up to date"]
        );
    }
}
