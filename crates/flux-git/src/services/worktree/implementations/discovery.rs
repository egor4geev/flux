use std::path::{Path, PathBuf};

use crate::cli::GitError;
use crate::repo::Repo;
use crate::services::worktree::WorktreeInfo;

/// Lists all worktrees (main and linked) attached to `repo`.
pub fn list_worktrees(repo: &Repo) -> Result<Vec<WorktreeInfo>, GitError> {
    let raw = repo
        .git()
        .read_only()
        .args(["worktree", "list", "--porcelain"])
        .output_string()?;
    let mut entries = Vec::new();
    let mut current: Option<WorktreeInfo> = None;

    for line in raw.lines() {
        if line.trim().is_empty() {
            if let Some(info) = current.take() {
                entries.push(info);
            }
            continue;
        }
        if let Some(path_str) = line.strip_prefix("worktree ") {
            if let Some(info) = current.take() {
                entries.push(info);
            }
            let p = PathBuf::from(path_str.trim());
            let path = flux_platform::path_style::canonicalize(&p).unwrap_or(p);
            let is_main = flux_platform::same_path(&path, &repo.work_dir);
            current = Some(WorktreeInfo {
                path,
                head: None,
                branch: None,
                is_main,
                is_bare: false,
                is_detached: false,
            });
        } else if let Some(info) = current.as_mut() {
            if let Some(head) = line.strip_prefix("HEAD ") {
                info.head = Some(head.trim().to_string());
            } else if let Some(branch) = line.strip_prefix("branch ") {
                let b = branch.trim();
                info.branch = Some(b.strip_prefix("refs/heads/").unwrap_or(b).to_string());
            } else if line == "bare" {
                info.is_bare = true;
            } else if line == "detached" {
                info.is_detached = true;
            }
        }
    }
    if let Some(info) = current {
        entries.push(info);
    }
    Ok(entries)
}

/// Resolves the shared common `.git` directory for any repository or linked worktree
/// (`git rev-parse --git-common-dir`), canonicalized so every worktree of the same repository maps
/// to the exact same cache key.
pub fn common_git_dir(path: &Path) -> Option<PathBuf> {
    let repo = Repo::discover(path)?;
    let raw = repo
        .git()
        .read_only()
        .args(["rev-parse", "--git-common-dir"])
        .output_string()
        .ok()?;
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return None;
    }
    let resolved = {
        let p = PathBuf::from(trimmed);
        if p.is_absolute() {
            p
        } else {
            repo.work_dir.join(p)
        }
    };
    Some(flux_platform::path_style::canonicalize(&resolved).unwrap_or(resolved))
}
