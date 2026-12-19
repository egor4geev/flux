use std::path::Path;

use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::status::{RepoState, RepoStatus, parse};

/// Reads the status of a repository: changed and untracked files (each untracked file, not just its
/// directory), the branch, the operation in progress.
pub fn status(repo: &Repo) -> Result<RepoStatus, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "status",
            "--porcelain=v2",
            "-z",
            "--branch",
            "--untracked-files=all",
        ])
        .output()?;
    let mut status = parse(&output);
    status.state = repo_state(&repo.git_dir);
    Ok(status)
}

/// Wholly untracked directories (relative, `/`, without the trailing slash): those `git status`
/// would show as one entry without `--untracked-files=all`. The tree colors them as untracked.
pub fn untracked_dirs(repo: &Repo) -> Result<Vec<String>, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "ls-files",
            "-z",
            "--others",
            "--directory",
            "--exclude-standard",
            "--no-empty-directory",
        ])
        .output_string()?;
    Ok(output
        .split('\0')
        .filter_map(|path| path.strip_suffix('/'))
        .map(str::to_string)
        .collect())
}

/// Ignored files and directories (relative, `/`; a directory without its trailing slash, and
/// without its contents): changes inside them don't change the status, so the watcher skips them.
pub fn ignored_paths(repo: &Repo) -> Result<Vec<String>, GitError> {
    let output = repo
        .git()
        .read_only()
        .args([
            "ls-files",
            "-z",
            "--others",
            "--ignored",
            "--exclude-standard",
            "--directory",
        ])
        .output_string()?;
    Ok(output
        .split('\0')
        .filter(|path| !path.is_empty())
        .map(|path| path.trim_end_matches('/').to_string())
        .collect())
}

/// The operation in progress, from the marker files git leaves in its directory.
pub fn repo_state(git_dir: &Path) -> RepoState {
    let has = |name: &str| git_dir.join(name).exists();
    if has("rebase-merge") || has("rebase-apply") {
        RepoState::Rebasing
    } else if has("MERGE_HEAD") {
        RepoState::Merging
    } else if has("CHERRY_PICK_HEAD") {
        RepoState::CherryPicking
    } else if has("REVERT_HEAD") {
        RepoState::Reverting
    } else if has("BISECT_LOG") {
        RepoState::Bisecting
    } else {
        RepoState::Normal
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::tests::init_repo;
    use crate::services::status::FileStatus;
    use std::fs;

    #[test]
    fn untracked_and_ignored_directories() {
        let dir = tempfile::tempdir().unwrap();
        let root = flux_platform::path_style::canonicalize(dir.path()).unwrap();
        let repo = init_repo(&root);
        fs::write(root.join(".gitignore"), "target/\n*.log\n").unwrap();
        fs::create_dir_all(root.join("src")).unwrap();
        fs::write(root.join("src/t.rs"), "t").unwrap();
        repo.git().args(["add", "."]).output().unwrap();
        repo.git()
            .args(["commit", "-q", "-m", "x"])
            .output()
            .unwrap();
        fs::create_dir_all(root.join("target/debug")).unwrap();
        fs::write(root.join("target/debug/a"), "a").unwrap();
        fs::write(root.join("src/b.log"), "b").unwrap();
        fs::create_dir_all(root.join("new/sub")).unwrap();
        fs::write(root.join("new/sub/f.rs"), "f").unwrap();
        fs::write(root.join("src/u.rs"), "u").unwrap();
        assert_eq!(untracked_dirs(&repo).unwrap(), vec!["new".to_string()]);
        assert_eq!(
            ignored_paths(&repo).unwrap(),
            vec!["src/b.log".to_string(), "target".to_string()]
        );
    }

    #[test]
    fn status_of_a_real_repository() {
        let dir = tempfile::tempdir().unwrap();
        let root = flux_platform::path_style::canonicalize(dir.path()).unwrap();
        let repo = init_repo(&root);
        fs::write(root.join("a.txt"), "one\n").unwrap();
        repo.git().args(["add", "a.txt"]).output().unwrap();
        repo.git()
            .args(["commit", "-q", "-m", "first"])
            .output()
            .unwrap();
        fs::write(root.join("a.txt"), "two\n").unwrap();
        fs::create_dir(root.join("new")).unwrap();
        fs::write(root.join("new/b.txt"), "b\n").unwrap();
        let status = status(&repo).unwrap();
        assert_eq!(status.branch.head.as_deref(), Some("main"));
        assert_eq!(status.state, RepoState::Normal);
        let summary: Vec<(&str, FileStatus)> = status
            .entries
            .iter()
            .map(|entry| (entry.path.as_str(), entry.status))
            .collect();
        assert_eq!(
            summary,
            vec![
                ("a.txt", FileStatus::Modified),
                ("new/b.txt", FileStatus::Untracked)
            ]
        );
    }
}
