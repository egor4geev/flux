use crate::cli::GitError;
use crate::repo::Repo;

/// Checks out a local branch, a tag or a commit (the last two detach HEAD). `force` throws away the
/// local changes in the way (`checkout --force`).
pub fn checkout(repo: &Repo, target: &str, force: bool) -> Result<(), GitError> {
    let mut command = repo.git().arg("checkout");
    if force {
        command = command.arg("--force");
    }
    // `--`: the target is a revision even if a file has its name.
    command.args([target, "--"]).output().map(drop)
}

/// Checks out a remote branch ("origin/feature/x") as a new local branch `local` tracking it.
pub fn checkout_remote(
    repo: &Repo,
    remote_branch: &str,
    local: &str,
    force: bool,
) -> Result<(), GitError> {
    let mut command = repo.git().arg("checkout");
    if force {
        command = command.arg("--force");
    }
    command
        .args(["-b", local, "--track", remote_branch])
        .output()
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ops::{Blocked, Outcome, blocked_by};
    use crate::services::branch::refs;
    use crate::testing::{Sandbox, branch, commit_all, git, head, read, write};

    #[test]
    fn checkout_of_branches_tags_and_remote_branches() {
        let sandbox = Sandbox::new();
        let (repo, remote) = sandbox.with_remote();
        let first = head(&repo);
        git(&repo, &["switch", "-q", "-c", "other"]);
        write(&repo, "a.txt", "one\nTWO\nthree\n");
        write(&repo, "new.txt", "committed\n");
        commit_all(&repo, "Other");
        git(&repo, &["switch", "-q", "main"]);
        git(&repo, &["tag", "v1"]);

        checkout(&repo, "other", false).unwrap();
        assert_eq!(branch(&repo), "other");
        checkout(&repo, "v1", false).unwrap();
        assert_eq!(branch(&repo), "", "a tag detaches HEAD");
        assert_eq!(head(&repo), first);
        checkout(&repo, "main", false).unwrap();

        // Local changes in the way: the error names them; Force throws them away.
        write(&repo, "a.txt", "one\nmine\nthree\n");
        let error = checkout(&repo, "other", false).unwrap_err();
        assert_eq!(
            blocked_by(&error),
            Some(Blocked {
                local: vec!["a.txt".into()],
                ..Default::default()
            })
        );
        checkout(&repo, "other", true).unwrap();
        assert_eq!(read(&repo, "a.txt"), "one\nTWO\nthree\n");
        checkout(&repo, "main", false).unwrap();

        // An untracked file in the way.
        write(&repo, "new.txt", "mine\n");
        let error = checkout(&repo, "other", false).unwrap_err();
        assert_eq!(
            blocked_by(&error).map(|blocked| blocked.untracked),
            Some(vec!["new.txt".to_string()])
        );
        std::fs::remove_file(repo.absolute("new.txt")).unwrap();

        // A remote branch becomes a local one tracking it.
        let teammate = sandbox.clone(&remote, "teammate");
        git(&teammate, &["switch", "-q", "-c", "feature/remote"]);
        write(&teammate, "r.txt", "r\n");
        commit_all(&teammate, "Remote");
        git(&teammate, &["push", "-q", "origin", "feature/remote"]);
        git(&repo, &["fetch", "-q", "origin"]);
        checkout_remote(&repo, "origin/feature/remote", "feature/remote", false).unwrap();
        assert_eq!(branch(&repo), "feature/remote");
        let refs = refs(&repo).unwrap();
        assert_eq!(
            refs.current().unwrap().upstream.as_deref(),
            Some("origin/feature/remote")
        );
    }

    #[test]
    fn smart_checkout_stashes_and_brings_changes_back() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "one\ntwo\nthree\nfour\nfive\n");
        write(&repo, "b.txt", "b\n");
        commit_all(&repo, "First");
        git(&repo, &["switch", "-q", "-c", "other"]);
        write(&repo, "a.txt", "one\nTWO\nthree\nfour\nfive\n");
        commit_all(&repo, "Other");
        git(&repo, &["switch", "-q", "main"]);
        // A change that doesn't conflict with the other branch comes back cleanly (changes on
        // adjacent lines would: git merges them as one).
        write(&repo, "a.txt", "one\ntwo\nthree\nfour\nFIVE\n");
        assert!(checkout(&repo, "other", false).is_err());
        let request = crate::StashRequest::default();
        let stash = crate::stash::stash_push_oid(&repo, &request)
            .unwrap()
            .unwrap();
        checkout(&repo, "other", false).unwrap();
        let outcome = crate::stash::stash_apply(&repo, &stash, true, false).unwrap();
        assert_eq!(outcome, Outcome::Done);
        assert_eq!(read(&repo, "a.txt"), "one\nTWO\nthree\nfour\nFIVE\n");
        assert!(crate::stashes(&repo).unwrap().is_empty());
        // One that does conflict: the stash stays, the file is to resolve.
        git(&repo, &["checkout", "-q", "--", "a.txt"]);
        write(&repo, "a.txt", "one\nmine\nthree\nfour\nfive\n");
        let stash = crate::stash::stash_push_oid(&repo, &request)
            .unwrap()
            .unwrap();
        checkout(&repo, "main", false).unwrap();
        let outcome = crate::stash::stash_apply(&repo, &stash, true, false).unwrap();
        assert_eq!(outcome, Outcome::Conflicts);
        assert_eq!(crate::stashes(&repo).unwrap()[0].oid, stash);
    }
}
