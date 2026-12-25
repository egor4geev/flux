//! Pull without a window: the remote it starts with, a remote branch split by the remotes, the
//! notification of its outcome.

use flux_git::Outcome;

use crate as git;
use flux_base::i18n::{tr, trf};
use flux_base::notifications::Notification;

/// The remote a pull starts with: the upstream's, otherwise `origin`, otherwise the first.
pub(crate) fn default_remote(remotes: &[String], upstream_remote: Option<&str>) -> Option<usize> {
    upstream_remote
        .and_then(|name| remotes.iter().position(|remote| remote == name))
        .or_else(|| remotes.iter().position(|remote| remote == "origin"))
        .or((!remotes.is_empty()).then_some(0))
}

/// `origin/feature/x` → (`origin`, `feature/x`), by the remotes that exist (a remote's name may
/// not contain `/`, a branch's may; the longest remote name wins).
pub(crate) fn split_remote_branch(name: &str, remotes: &[String]) -> Option<(String, String)> {
    remotes
        .iter()
        .filter_map(|remote| {
            let branch = name.strip_prefix(remote.as_str())?.strip_prefix('/')?;
            (!branch.is_empty()).then(|| (remote.clone(), branch.to_string()))
        })
        .max_by_key(|(remote, _)| remote.len())
}

/// The notification of a pull's outcome (`source` — "origin/main", `target` — the current branch).
pub(crate) fn pull_notification(
    outcome: Outcome,
    source: &str,
    target: &str,
) -> Option<Notification> {
    Some(match outcome {
        Outcome::UpToDate => Notification::info(tr("Already up to date"))
            .body(trf("{0} has nothing {1} doesn't have", &[&source, &target])),
        Outcome::FastForward | Outcome::Done => {
            Notification::success(trf("Pulled {0} into {1}", &[&source, &target]))
        }
        Outcome::Conflicts | Outcome::Paused(_) => {
            Notification::warning(tr("Pull stopped on conflicts"))
                .body(tr("Resolve the conflicts, then commit or continue"))
                .action(tr("Resolve…"), git::ResolveConflicts)
                .action(tr("Abort"), git::AbortOperation)
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn remote_branches_split_by_the_remotes_that_exist() {
        let remotes = vec!["origin".to_string(), "my-fork".to_string()];
        assert_eq!(
            split_remote_branch("origin/feature/x", &remotes),
            Some(("origin".into(), "feature/x".into()))
        );
        assert_eq!(split_remote_branch("gone/main", &remotes), None);
        assert_eq!(split_remote_branch("origin/", &remotes), None);
        assert_eq!(default_remote(&remotes, Some("my-fork")), Some(1));
        assert_eq!(default_remote(&remotes, None), Some(0));
        assert_eq!(default_remote(&[], None), None);
    }
}
