use std::collections::BTreeMap;

use crate::cli::{Cancel, GitError};
use crate::push::{PushProgress, progress_reader};
use crate::repo::Repo;
use crate::services::sync::FetchResult;

/// Fetches `remote` (`None` — every remote), pruning remote branches that are gone. What changed is
/// found by comparing the remote branches before and after.
pub fn fetch(
    repo: &Repo,
    remote: Option<&str>,
    mut on_progress: impl FnMut(PushProgress) + Send,
    cancel: &Cancel,
) -> Result<FetchResult, GitError> {
    let before = remote_branches(repo)?;
    let command = repo.git().args(["fetch", "--prune", "--progress"]);
    let command = match remote {
        Some(remote) => command.arg(remote),
        None => command.arg("--all"),
    };
    command.run(Some(cancel), progress_reader(&mut on_progress))?;
    let after = remote_branches(repo)?;
    let mut result = FetchResult::default();
    for (name, new) in &after {
        match before.get(name) {
            None => result.new_branches.push(name.clone()),
            Some(old) if old != new => {
                let count = count_commits(repo, &format!("{old}..{new}"));
                result.updated.push((name.clone(), count));
            }
            Some(_) => {}
        }
    }
    result.pruned = before
        .keys()
        .filter(|name| !after.contains_key(*name))
        .cloned()
        .collect();
    Ok(result)
}

/// The remote branches ("origin/main") and their commits; a remote's `HEAD` is left out.
fn remote_branches(repo: &Repo) -> Result<BTreeMap<String, String>, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "for-each-ref",
            "--format=%(refname)%00%(objectname)%00%(symref)",
            "refs/remotes",
        ])
        .output_string()?;
    Ok(output
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('\0');
            let name = fields.next()?.strip_prefix("refs/remotes/")?;
            let oid = fields.next()?;
            let symref = fields.next().unwrap_or("");
            symref
                .is_empty()
                .then(|| (name.to_string(), oid.to_string()))
        })
        .collect())
}

/// `git rev-list --count <range>`; 0 when it can't be counted.
pub(in crate::services::sync) fn count_commits(repo: &Repo, range: &str) -> u32 {
    repo.git()
        .read_only()
        .args(["rev-list", "--count", range])
        .output_string()
        .ok()
        .and_then(|count| count.trim().parse().ok())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::sync::quiet;
    use crate::testing::{Sandbox, commit_all, git, write};

    #[test]
    fn fetch_reports_new_updated_and_pruned_branches() {
        let sandbox = Sandbox::new();
        let (repo, remote) = sandbox.with_remote();
        git(&repo, &["push", "-q", "origin", "main:old"]);
        git(&repo, &["fetch", "-q", "origin"]);
        let other = sandbox.clone(&remote, "other");
        write(&other, "b.txt", "b\n");
        commit_all(&other, "B1");
        write(&other, "b.txt", "bb\n");
        commit_all(&other, "B2");
        git(&other, &["push", "-q", "origin", "main", "main:new"]);
        git(&other, &["push", "-q", "origin", "--delete", "old"]);
        let mut steps = 0;
        let result = fetch(&repo, None, |_| steps += 1, &Cancel::new()).unwrap();
        assert_eq!(result.updated, [("origin/main".to_string(), 2)]);
        assert_eq!(result.new_branches, ["origin/new"]);
        assert_eq!(result.pruned, ["origin/old"]);
        assert!(
            fetch(&repo, Some("origin"), quiet(), &Cancel::new())
                .unwrap()
                .is_empty()
        );
        let _ = steps;
    }
}
