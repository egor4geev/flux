//! The branch flows' jobs of several steps outside the window: restoring a deleted remote branch
//! (its commit pushed back under its name).

use flux_git::{GitError, Repo};

/// Pushes `oid` back as `remote_branch` ("origin/feature/x") on its remote, found by the name's
/// prefix; runs in `GitStore::run`'s background task.
pub(in crate::git) fn restore_remote_branch(
    repo: &Repo,
    remote_branch: &str,
    oid: &str,
) -> Result<(), GitError> {
    let remotes = flux_git::remotes(repo)?;
    let (remote, branch) = remotes
        .iter()
        .find_map(|remote| {
            let branch = remote_branch
                .strip_prefix(remote.name.as_str())?
                .strip_prefix('/')?;
            Some((remote.name.clone(), branch.to_string()))
        })
        .ok_or_else(|| GitError::Failed {
            command: "git push".into(),
            message: format!("No remote for {remote_branch}"),
        })?;
    repo.git()
        .arg("push")
        .arg(&remote)
        .arg(format!("{oid}:refs/heads/{branch}"))
        .output()
        .map(drop)
}
