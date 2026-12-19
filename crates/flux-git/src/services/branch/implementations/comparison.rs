use crate::cli::GitError;
use crate::push::{COMMIT_FORMAT, CommitInfo, parse_commits};
use crate::repo::Repo;
use crate::status::{FileChange, FileStatus, parse_name_status};

/// Commits of `branch` that aren't in `into`, newest first (at most `limit`): what deleting it
/// would lose.
pub fn unmerged_commits(
    repo: &Repo,
    branch: &str,
    into: &str,
    limit: usize,
) -> Result<Vec<CommitInfo>, GitError> {
    log_range(repo, branch, into, limit)
}

/// `git log <from> ^<not>` in the [`CommitInfo`] format.
fn log_range(
    repo: &Repo,
    from: &str,
    not: &str,
    limit: usize,
) -> Result<Vec<CommitInfo>, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "log",
            &format!("-n{limit}"),
            COMMIT_FORMAT,
            from,
            &format!("^{not}"),
            "--",
        ])
        .output_string()?;
    Ok(parse_commits(&output))
}

/// The commit a revision names (`rev-parse --verify <rev>^{commit}`); `None` — no such commit.
pub fn resolve(repo: &Repo, rev: &str) -> Result<Option<String>, GitError> {
    match repo
        .git()
        .read_only()
        .args(["rev-parse", "--verify", "-q", &format!("{rev}^{{commit}}")])
        .output_string()
    {
        Ok(oid) => Ok(Some(oid.trim().to_string()).filter(|oid| !oid.is_empty())),
        Err(GitError::Failed { .. }) => Ok(None),
        Err(err) => Err(err),
    }
}

/// The commits of `a` that aren't in `b` and those of `b` that aren't in `a`, newest first (at most
/// `limit` each): "Compare with Current".
pub fn compare_commits(
    repo: &Repo,
    a: &str,
    b: &str,
    limit: usize,
) -> Result<(Vec<CommitInfo>, Vec<CommitInfo>), GitError> {
    Ok((log_range(repo, a, b, limit)?, log_range(repo, b, a, limit)?))
}

/// The files that differ between `from` and `to` (`None` — the working tree, uncommitted changes
/// included), with their status as a change from `from` to `to`; relative paths, `/`.
pub fn diff_files(
    repo: &Repo,
    from: &str,
    to: Option<&str>,
) -> Result<Vec<(FileStatus, String)>, GitError> {
    Ok(diff_changes(repo, from, to)?
        .into_iter()
        .map(|file| (file.status, file.path))
        .collect())
}

/// [`diff_files`] with the old path of a renamed file (to read the file at `from`).
pub fn diff_changes(
    repo: &Repo,
    from: &str,
    to: Option<&str>,
) -> Result<Vec<FileChange>, GitError> {
    let mut command = repo
        .git()
        .read_only()
        .args(["diff", "--name-status", "-z", "-M", from]);
    if let Some(to) = to {
        command = command.arg(to);
    }
    let output = command.arg("--").output_string()?;
    Ok(parse_name_status(&output))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::{Sandbox, commit_all, git, oid, write};

    #[test]
    fn revisions_are_compared() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "a\n");
        write(
            &repo,
            "old.txt",
            "a file that is renamed\nwith several lines\nof text\n",
        );
        commit_all(&repo, "First");
        git(&repo, &["switch", "-q", "-c", "feature"]);
        git(&repo, &["mv", "old.txt", "new.txt"]);
        write(&repo, "f.txt", "f\n");
        commit_all(&repo, "Feature");
        git(&repo, &["switch", "-q", "main"]);
        write(&repo, "a.txt", "main\n");
        commit_all(&repo, "Main 1");
        write(&repo, "b.txt", "b\n");
        commit_all(&repo, "Main 2");

        let (theirs, ours) = compare_commits(&repo, "feature", "main", 100).unwrap();
        let summaries = |commits: &[CommitInfo]| {
            commits
                .iter()
                .map(|c| c.summary.clone())
                .collect::<Vec<_>>()
        };
        assert_eq!(summaries(&theirs), ["Feature"]);
        assert_eq!(summaries(&ours), ["Main 2", "Main 1"]);

        let changes = diff_changes(&repo, "main", Some("feature")).unwrap();
        let renamed = changes
            .iter()
            .find(|c| c.status == FileStatus::Renamed)
            .unwrap();
        assert_eq!(renamed.path, "new.txt");
        assert_eq!(renamed.orig_path.as_deref(), Some("old.txt"));
        let mut files = diff_files(&repo, "main", Some("feature")).unwrap();
        files.sort();
        assert!(files.contains(&(FileStatus::Added, "f.txt".to_string())));
        assert!(files.contains(&(FileStatus::Modified, "a.txt".to_string())));
        // Against the working tree, uncommitted changes count.
        write(&repo, "b.txt", "changed\n");
        let files = diff_files(&repo, "HEAD", None).unwrap();
        assert_eq!(files, [(FileStatus::Modified, "b.txt".to_string())]);

        assert_eq!(
            resolve(&repo, "feature").unwrap(),
            Some(oid(&repo, "feature"))
        );
        assert_eq!(resolve(&repo, "no-such-thing").unwrap(), None);
    }
}
