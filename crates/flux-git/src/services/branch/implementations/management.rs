use crate::cli::{Cancel, GitError};
use crate::ops::rev_parse;
use crate::push::{PushProgress, progress_reader};
use crate::repo::Repo;
use crate::services::branch::DeletedBranch;

/// Whether `name` can be a new branch's name (the rules of `git check-ref-format --branch`); the
/// reason why not, in English, for the dialog.
pub fn check_branch_name(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("Enter a branch name");
    }
    if name == "@" || name == "HEAD" {
        return Err("This name is reserved");
    }
    if name.starts_with('-') {
        return Err("A branch name can't start with “-”");
    }
    if name.starts_with('/') || name.ends_with('/') || name.contains("//") {
        return Err("Slashes can't start or end a name or come twice");
    }
    if name.ends_with('.') || name.contains("..") || name.contains("@{") {
        return Err("A branch name can't contain “..”, “@{” or end with “.”");
    }
    if name
        .chars()
        .any(|c| c.is_control() || c.is_whitespace() || "~^:?*[\\".contains(c))
    {
        return Err("A branch name can't contain spaces or ~ ^ : ? * [ \\");
    }
    if name
        .split('/')
        .any(|part| part.starts_with('.') || part.ends_with(".lock"))
    {
        return Err("A part of the name can't start with “.” or end with “.lock”");
    }
    Ok(())
}

/// A new branch `name` at `start` (a branch, a tag, a commit, "HEAD"); `checkout` — switch to it
/// (local changes come along); `overwrite` — reset an existing branch of that name (`-B`).
pub fn create_branch(
    repo: &Repo,
    name: &str,
    start: &str,
    checkout: bool,
    overwrite: bool,
) -> Result<(), GitError> {
    let command = match (checkout, overwrite) {
        (true, false) => repo.git().args(["checkout", "-b"]),
        (true, true) => repo.git().args(["checkout", "-B"]),
        (false, false) => repo.git().arg("branch"),
        (false, true) => repo.git().args(["branch", "--force"]),
    };
    command.args([name, start]).output().map(drop)
}

/// Renames a local branch; `unset_upstream` — it stops tracking (the remote branch keeps the old
/// name).
pub fn rename_branch(
    repo: &Repo,
    old: &str,
    new: &str,
    unset_upstream: bool,
) -> Result<(), GitError> {
    repo.git().args(["branch", "-m", old, new]).output()?;
    if unset_upstream && upstream_of(repo, new).is_some() {
        repo.git()
            .args(["branch", "--unset-upstream", new])
            .output()?;
    }
    Ok(())
}

/// The upstream of a local branch ("origin/main"), if it has one.
fn upstream_of(repo: &Repo, branch: &str) -> Option<String> {
    repo.git()
        .read_only()
        .args([
            "for-each-ref",
            "--format=%(upstream:short)",
            &format!("refs/heads/{branch}"),
        ])
        .output_string()
        .ok()
        .map(|upstream| upstream.trim().to_string())
        .filter(|upstream| !upstream.is_empty())
}

/// Deletes a local branch. Without `force`, a branch that isn't merged into HEAD (or its upstream)
/// fails — [`is_not_fully_merged`] tells this error apart.
pub fn delete_branch(repo: &Repo, name: &str, force: bool) -> Result<DeletedBranch, GitError> {
    let oid = rev_parse(repo, &format!("refs/heads/{name}")).ok_or_else(|| GitError::Failed {
        command: "git branch -d".into(),
        message: format!("error: branch '{name}' not found"),
    })?;
    let upstream = upstream_of(repo, name);
    repo.git()
        .args(["branch", if force { "-D" } else { "-d" }, name])
        .output()?;
    Ok(DeletedBranch {
        name: name.to_string(),
        oid,
        upstream,
    })
}

/// The error of [`delete_branch`] for a branch with commits found nowhere else.
pub fn is_not_fully_merged(error: &GitError) -> bool {
    matches!(error, GitError::Failed { message, .. } if message.contains("not fully merged"))
}

/// Brings a deleted branch back at its commit.
pub fn restore_branch(repo: &Repo, name: &str, oid: &str) -> Result<(), GitError> {
    repo.git().args(["branch", name, oid]).output().map(drop)
}

/// Deletes a tag locally; returns what the tag pointed to — the tag object of an annotated tag, a
/// commit of a lightweight one — for [`restore_tag`].
pub fn delete_tag(repo: &Repo, name: &str) -> Result<String, GitError> {
    let target = repo
        .git()
        .read_only()
        .args(["rev-parse", "--verify", "-q", &format!("refs/tags/{name}")])
        .output_string()
        .map(|oid| oid.trim().to_string())
        .map_err(|_| GitError::Failed {
            command: "git tag -d".into(),
            message: format!("error: tag '{name}' not found"),
        })?;
    repo.git().args(["tag", "-d", name]).output()?;
    Ok(target)
}

/// Brings a deleted tag back exactly as it was (`target` from [`delete_tag`]).
pub fn restore_tag(repo: &Repo, name: &str, target: &str) -> Result<(), GitError> {
    repo.git()
        .args(["update-ref", &format!("refs/tags/{name}"), target, ""])
        .output()
        .map(drop)
}

/// Deletes a branch on its remote (`git push <remote> --delete <branch>`); `branch` — without the
/// remote.
pub fn delete_remote_branch(
    repo: &Repo,
    remote: &str,
    branch: &str,
    mut on_progress: impl FnMut(PushProgress) + Send,
    cancel: &Cancel,
) -> Result<(), GitError> {
    repo.git()
        .args([
            "push",
            "--progress",
            "--delete",
            remote,
            &format!("refs/heads/{branch}"),
        ])
        .run(Some(cancel), progress_reader(&mut on_progress))
        .map(drop)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::services::branch::{resolve, unmerged_commits};
    use crate::testing::{Sandbox, branch, commit_all, git, head, oid, write};

    #[test]
    fn branch_names_follow_git_rules() {
        for good in ["main", "feature/x", "fix-1.2", "jd/2026.1", "ветка"] {
            assert_eq!(check_branch_name(good), Ok(()), "{good}");
        }
        for bad in [
            "", "-x", "a b", "a..b", "a~1", "a^", "a:b", "a?", "a*", "a[", "a\\b", "/a", "a/",
            "a//b", "a.", ".a", "a/.b", "a.lock", "a@{1}", "@", "HEAD",
        ] {
            assert!(check_branch_name(bad).is_err(), "{bad:?}");
        }
    }

    #[test]
    fn branches_are_created_renamed_deleted_and_restored() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "a\n");
        let first = commit_all(&repo, "First");
        write(&repo, "a.txt", "b\n");
        let second = commit_all(&repo, "Second");

        create_branch(&repo, "x", "HEAD", false, false).unwrap();
        assert_eq!(branch(&repo), "main");
        assert_eq!(oid(&repo, "x"), second);
        create_branch(&repo, "y", &first, true, false).unwrap();
        assert_eq!(branch(&repo), "y");
        assert_eq!(head(&repo), first);
        assert!(create_branch(&repo, "x", &first, false, false).is_err());
        create_branch(&repo, "x", &first, false, true).unwrap();
        assert_eq!(oid(&repo, "x"), first);

        // Rename, and stop tracking.
        git(&repo, &["branch", "-q", "-u", "main", "y"]);
        rename_branch(&repo, "y", "z", true).unwrap();
        assert_eq!(branch(&repo), "z");
        assert_eq!(upstream_of(&repo, "z"), None);
        git(&repo, &["branch", "-q", "-u", "main", "z"]);
        rename_branch(&repo, "z", "w", false).unwrap();
        assert_eq!(upstream_of(&repo, "w").as_deref(), Some("main"));

        // A branch with a commit of its own isn't fully merged.
        write(&repo, "w.txt", "w\n");
        let own = commit_all(&repo, "Own");
        git(&repo, &["switch", "-q", "main"]);
        git(&repo, &["branch", "-q", "--unset-upstream", "w"]);
        let error = delete_branch(&repo, "w", false).unwrap_err();
        assert!(is_not_fully_merged(&error), "{error:?}");
        let lost = unmerged_commits(&repo, "w", "main", 10).unwrap();
        assert_eq!(lost.len(), 1);
        assert_eq!(lost[0].summary, "Own");
        let deleted = delete_branch(&repo, "w", true).unwrap();
        assert_eq!(deleted.oid, own);
        assert_eq!(deleted.upstream, None);
        assert!(resolve(&repo, "w").unwrap().is_none());
        restore_branch(&repo, "w", &deleted.oid).unwrap();
        assert_eq!(oid(&repo, "w"), own);
        // A merged branch goes without force.
        assert_eq!(delete_branch(&repo, "x", false).unwrap().oid, first);

        // Tags come back as they were: an annotated tag stays annotated.
        git(&repo, &["tag", "-a", "v1", "-m", "One"]);
        let target = delete_tag(&repo, "v1").unwrap();
        assert!(resolve(&repo, "v1").unwrap().is_none());
        restore_tag(&repo, "v1", &target).unwrap();
        assert_eq!(git(&repo, &["cat-file", "-t", "v1"]).trim(), "tag");
        assert!(
            restore_tag(&repo, "v1", &target).is_err(),
            "never overwrites"
        );
    }

    #[test]
    fn remote_branches_are_deleted_on_the_remote() {
        let sandbox = Sandbox::new();
        let (repo, remote) = sandbox.with_remote();
        git(&repo, &["push", "-q", "origin", "main:gone"]);
        git(&repo, &["fetch", "-q", "origin"]);
        let mut steps = Vec::new();
        delete_remote_branch(
            &repo,
            "origin",
            "gone",
            |step| steps.push(step),
            &Cancel::new(),
        )
        .unwrap();
        let listed = crate::cli::GitCommand::new(&sandbox.root)
            .args(["ls-remote", "--heads", &crate::testing::url(&remote)])
            .output_string()
            .unwrap();
        assert!(!listed.contains("refs/heads/gone"), "{listed}");
        assert!(
            resolve(&repo, "refs/remotes/origin/gone")
                .unwrap()
                .is_none()
        );
    }
}
