use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::log::{CommitDetails, LOG_FORMAT, parse_commit, records};
use crate::status::parse_name_status;

/// A commit with its whole message and changed files.
pub fn commit_details(repo: &Repo, oid: &str) -> Result<CommitDetails, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "show",
            "-s",
            "--no-show-signature",
            "--no-color",
            // The header, then the committer's e-mail and the whole message after NULs.
            &format!("{LOG_FORMAT}%x00%ce%x00%B"),
            oid,
            "--",
        ])
        .output_string()?;
    let (header, rest) = records(&output).next().ok_or_else(|| GitError::Failed {
        command: "git show".into(),
        message: format!("No commit {oid}"),
    })?;
    let commit = parse_commit(header).ok_or_else(|| GitError::Failed {
        command: "git show".into(),
        message: format!("Unexpected output for {oid}"),
    })?;
    let mut rest = rest.strip_prefix('\0').unwrap_or(rest).splitn(2, '\0');
    let committer_email = rest.next().unwrap_or_default().to_string();
    let message = rest.next().unwrap_or_default().trim_end().to_string();
    let mut command = repo.git().read_only().args([
        "diff-tree",
        "-r",
        "-z",
        "-M",
        "--name-status",
        "--no-commit-id",
    ]);
    command = match commit.parents.first() {
        Some(parent) => command.args([parent.as_str(), commit.oid.as_str()]),
        None => command.args(["--root", commit.oid.as_str()]),
    };
    let files = parse_name_status(&command.output_string()?);
    Ok(CommitDetails {
        commit,
        message,
        committer_email,
        files,
    })
}

/// The branches that contain a commit, local then remote ("main", "origin/main"): "In 3 branches"
/// of the commit pane.
pub fn branches_containing(repo: &Repo, oid: &str) -> Result<Vec<String>, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "for-each-ref",
            "--format=%(refname)%00%(symref)",
            "--contains",
            oid,
            "refs/heads",
            "refs/remotes",
        ])
        .output_string()?;
    let mut local = Vec::new();
    let mut remote = Vec::new();
    for line in output.lines() {
        let (name, symref) = line.split_once('\0').unwrap_or((line, ""));
        // A remote's HEAD only points at one of its branches.
        if !symref.is_empty() {
            continue;
        }
        if let Some(name) = name.strip_prefix("refs/heads/") {
            local.push(name.to_string());
        } else if let Some(name) = name.strip_prefix("refs/remotes/") {
            remote.push(name.to_string());
        }
    }
    local.extend(remote);
    Ok(local)
}

/// Whether a commit is on a remote already (reachable from a remote branch): rewriting it
/// (reword, squash, drop) would need a force push — the window asks first.
pub fn is_pushed(repo: &Repo, oid: &str) -> Result<bool, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "for-each-ref",
            "--count=1",
            "--format=%(refname)",
            "--contains",
            oid,
            "refs/remotes",
        ])
        .output_string()?;
    Ok(!output.trim().is_empty())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::status::FileStatus;
    use crate::testing::{Sandbox, commit_all, git, write};

    #[test]
    fn details_of_a_commit() {
        let sandbox = Sandbox::new();
        let repo = sandbox.repo("r");
        write(&repo, "a.txt", "1\n");
        write(&repo, "old.txt", "a\nb\nc\nd\n");
        let root = commit_all(&repo, "Root");
        git(&repo, &["mv", "old.txt", "new.txt"]);
        write(&repo, "a.txt", "2\n");
        git(&repo, &["add", "-A"]);
        git(
            &repo,
            &[
                "commit",
                "-q",
                "-m",
                "Subject line",
                "-m",
                "Body text.\nMore.",
            ],
        );
        let second = crate::testing::head(&repo);

        let details = commit_details(&repo, &second).unwrap();
        assert_eq!(details.commit.oid, second);
        assert_eq!(details.commit.parents, std::slice::from_ref(&root));
        assert_eq!(details.commit.summary, "Subject line");
        assert_eq!(details.message, "Subject line\n\nBody text.\nMore.");
        assert_eq!(details.committer_email, "test@flux.dev");
        let mut files = details.files.clone();
        files.sort_by(|a, b| a.path.cmp(&b.path));
        assert_eq!(files.len(), 2);
        assert_eq!(files[0].path, "a.txt");
        assert_eq!(files[0].status, FileStatus::Modified);
        assert_eq!(files[1].path, "new.txt");
        assert_eq!(files[1].status, FileStatus::Renamed);
        assert_eq!(files[1].orig_path.as_deref(), Some("old.txt"));

        let details = commit_details(&repo, &root).unwrap();
        assert_eq!(details.files.len(), 2);
        assert!(
            details
                .files
                .iter()
                .all(|file| file.status == FileStatus::Added)
        );
        assert!(commit_details(&repo, "nope").is_err());
    }

    #[test]
    fn branches_containing_and_pushed() {
        let sandbox = Sandbox::new();
        let (repo, _) = sandbox.with_remote();
        let first = crate::testing::head(&repo);
        git(&repo, &["checkout", "-q", "-b", "feature"]);
        write(&repo, "b.txt", "b\n");
        let local = commit_all(&repo, "Local only");
        assert_eq!(
            branches_containing(&repo, &first).unwrap(),
            ["feature", "main", "origin/main"]
        );
        assert_eq!(branches_containing(&repo, &local).unwrap(), ["feature"]);
        assert!(is_pushed(&repo, &first).unwrap());
        assert!(!is_pushed(&repo, &local).unwrap());
    }
}
