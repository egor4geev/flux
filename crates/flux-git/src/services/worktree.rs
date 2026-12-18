//! Isolated linked `git worktree` creation and cleanup (ADR-045, Part 4).
//!
//! Automation background tasks run inside temporary linked worktrees outside the user's open
//! working tree so the main editor branch and unstaged edits are never touched.

use std::fs;
use std::path::{Path, PathBuf};

use crate::branch::check_branch_name;
use crate::cli::GitError;
use crate::repo::Repo;

/// One entry reported by `git worktree list --porcelain`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeInfo {
    pub path: PathBuf,
    pub head: Option<String>,
    pub branch: Option<String>,
    pub is_main: bool,
    pub is_bare: bool,
    pub is_detached: bool,
}

/// Handle to a created linked worktree returned by [`create_worktree`] / [`create_unique_worktree`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorktreeHandle {
    pub path: PathBuf,
    pub branch: String,
    pub repo_root: PathBuf,
    pub created_branch: bool,
}

/// Converts an arbitrary rendered template (e.g. `"fix/PROJ-123: handle spaces"`) into a valid git
/// branch name that passes [`check_branch_name`].
pub fn sanitize_branch_name(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut prev_sep = false;
    for ch in raw.trim().chars() {
        let valid = ch.is_ascii_alphanumeric() || matches!(ch, '/' | '-' | '_' | '.');
        if valid {
            out.push(ch);
            prev_sep = false;
        } else if !prev_sep && !out.is_empty() {
            out.push('-');
            prev_sep = true;
        }
    }
    // Collapse forbidden sequences (`..`, `//`, leading/trailing `/`, `.`, `-`, `.lock`).
    let mut parts: Vec<String> = out
        .split('/')
        .filter_map(|seg| {
            let mut s = seg.replace("..", "-");
            while s.starts_with('.') || s.starts_with('-') {
                s.remove(0);
            }
            while s.ends_with('.') || s.ends_with('-') {
                s.pop();
            }
            if s.ends_with(".lock") {
                s.truncate(s.len().saturating_sub(5));
                while s.ends_with('.') || s.ends_with('-') {
                    s.pop();
                }
            }
            (!s.is_empty()).then_some(s)
        })
        .collect();
    if parts.is_empty() {
        parts.push("flux-flow".into());
        parts.push("task".into());
    }
    let mut candidate = parts.join("/");
    if candidate.len() > 80 {
        candidate.truncate(80);
        while candidate.ends_with('/') || candidate.ends_with('.') || candidate.ends_with('-') {
            candidate.pop();
        }
    }
    if !candidate.is_empty() && check_branch_name(&candidate).is_ok() {
        candidate
    } else {
        "flux-flow/task".into()
    }
}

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

/// Returns whether local branch `refs/heads/<branch>` exists in `repo`.
fn local_branch_exists(repo: &Repo, branch: &str) -> bool {
    let full_ref = format!("refs/heads/{branch}");
    repo.git()
        .read_only()
        .args(["show-ref", "--verify", "--quiet", &full_ref])
        .output()
        .is_ok()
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

/// Resolves symlinks on the nearest existing ancestor of `path`, normalizing `..` and `.` segments
/// before re-attaching the missing tail.
fn resolve_possibly_missing_path(path: &Path) -> PathBuf {
    let mut normalized = PathBuf::new();
    for comp in path.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                normalized.pop();
            }
            other => normalized.push(other),
        }
    }
    let mut tail = Vec::new();
    let mut cur = normalized.as_path();
    while !cur.exists() {
        let Some(name) = cur.file_name() else {
            break;
        };
        tail.push(name.to_os_string());
        let Some(parent) = cur.parent() else {
            break;
        };
        cur = parent;
    }
    let mut base =
        flux_platform::path_style::canonicalize(cur).unwrap_or_else(|_| cur.to_path_buf());
    for part in tail.into_iter().rev() {
        base.push(part);
    }
    base
}

/// Creates a new isolated linked worktree at `dir` on `branch` (without touching `repo.work_dir`).
///
/// Rejects invalid branch names, refuses to nest `dir` inside `repo.work_dir`, and fails if `dir`
/// already exists and is non-empty or if `branch` is already checked out in another worktree.
pub fn create_worktree(
    repo: &Repo,
    dir: &Path,
    branch: &str,
    start_point: Option<&str>,
) -> Result<WorktreeHandle, GitError> {
    if let Err(msg) = check_branch_name(branch) {
        return Err(GitError::Failed {
            command: "git worktree add".into(),
            message: msg.into(),
        });
    }
    if let Some(sp) = start_point
        && (sp.is_empty() || sp.starts_with('-'))
    {
        return Err(GitError::Failed {
            command: "git worktree add".into(),
            message: format!("Invalid start point '{sp}'"),
        });
    }
    // Canonicalize the nearest existing ancestor so macOS `/var` ↔ `/private/var` symlinks
    // cannot bypass the "outside main repo" guard.
    let resolved_dir = resolve_possibly_missing_path(dir);
    if resolved_dir.starts_with(&repo.work_dir) {
        return Err(GitError::Failed {
            command: "git worktree add".into(),
            message: "Worktree directory must be outside the main repository working tree.".into(),
        });
    }
    if dir.exists() && fs::read_dir(dir).is_ok_and(|mut it| it.next().is_some()) {
        return Err(GitError::Failed {
            command: "git worktree add".into(),
            message: format!("Worktree directory already exists: {}", dir.display()),
        });
    }
    if let Some(parent) = dir.parent() {
        fs::create_dir_all(parent)?;
    }

    let exists = local_branch_exists(repo, branch);
    let mut cmd = repo.git();
    if exists {
        cmd = cmd
            .arg("worktree")
            .arg("add")
            .arg("--")
            .arg(dir)
            .arg(branch);
    } else {
        cmd = cmd
            .arg("worktree")
            .arg("add")
            .arg("-b")
            .arg(branch)
            .arg("--")
            .arg(dir);
        if let Some(sp) = start_point {
            cmd = cmd.arg(sp);
        }
    }
    cmd.output()?;

    let canonical =
        flux_platform::path_style::canonicalize(dir).unwrap_or_else(|_| dir.to_path_buf());
    Ok(WorktreeHandle {
        path: canonical,
        branch: branch.to_string(),
        repo_root: repo.work_dir.clone(),
        created_branch: !exists,
    })
}

/// Creates a linked worktree on a **fresh** branch derived from `base_branch` (sanitized),
/// automatically appending `-2`, `-3`, … whenever `branch` already exists locally OR is checked out
/// in any worktree. This guarantees automated runs never commit onto an existing branch (like
/// `main` or a leftover branch from an earlier tainted run).
pub fn create_unique_worktree(
    repo: &Repo,
    dir: &Path,
    base_branch: &str,
    start_point: Option<&str>,
) -> Result<WorktreeHandle, GitError> {
    let base = sanitize_branch_name(base_branch);
    let checked_out: Vec<String> = list_worktrees(repo)
        .unwrap_or_default()
        .into_iter()
        .filter_map(|wt| wt.branch)
        .collect();

    let mut branch = base.clone();
    let mut suffix = 2usize;
    while checked_out.iter().any(|b| b == &branch) || local_branch_exists(repo, &branch) {
        branch = format!("{base}-{suffix}");
        suffix += 1;
    }
    create_worktree(repo, dir, &branch, start_point)
}

/// Removes a linked worktree and prunes git's worktree metadata. Refuses to remove the main repo.
pub fn remove_worktree(repo: &Repo, path: &Path, force: bool) -> Result<(), GitError> {
    let canonical =
        flux_platform::path_style::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    if flux_platform::same_path(&canonical, &repo.work_dir) {
        return Err(GitError::Failed {
            command: "git worktree remove".into(),
            message: "Refusing to remove the main repository working tree.".into(),
        });
    }
    if canonical.exists() {
        let mut cmd = repo.git().arg("worktree").arg("remove");
        if force {
            cmd = cmd.arg("--force");
        }
        cmd = cmd.arg("--").arg(&canonical);
        cmd.output()?;
    }
    let _ = prune_worktrees(repo);
    Ok(())
}

/// Runs `git worktree prune` to drop stale administrative records for deleted worktrees.
pub fn prune_worktrees(repo: &Repo) -> Result<(), GitError> {
    repo.git().args(["worktree", "prune"]).output()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::repo::tests::init_repo;

    fn make_commit(repo: &Repo, file: &str, content: &str, msg: &str) {
        fs::write(repo.work_dir.join(file), content).unwrap();
        repo.git().args(["add", file]).output().unwrap();
        repo.git()
            .args(["commit", "-q", "-m", msg])
            .output()
            .unwrap();
    }

    #[test]
    fn sanitize_branch_name_handles_arbitrary_templates() {
        assert_eq!(sanitize_branch_name("fix/PROJ-42"), "fix/PROJ-42");
        assert_eq!(
            sanitize_branch_name("  --fix//my..weird task.lock  "),
            "fix/my-weird-task"
        );
        assert_eq!(sanitize_branch_name("..."), "flux-flow/task");
        assert!(check_branch_name(&sanitize_branch_name("feat: hello world")).is_ok());
    }

    #[test]
    fn create_and_remove_worktree_isolates_from_main_working_tree() {
        let base = tempfile::tempdir().unwrap();
        let main_dir = base.path().join("main-repo");
        let wt_dir = base.path().join("worktrees/task-1");
        fs::create_dir_all(&main_dir).unwrap();
        let repo = init_repo(&main_dir);
        make_commit(&repo, "README.md", "initial\n", "init");

        // Leave an uncommitted dirty file in the main repo — must stay untouched!
        fs::write(repo.work_dir.join("dirty.txt"), "user work in progress").unwrap();

        let handle = create_worktree(&repo, &wt_dir, "flux/task-1", None).unwrap();
        assert!(handle.created_branch);
        assert!(handle.path.join("README.md").exists());
        assert!(!handle.path.join("dirty.txt").exists());

        // Commit inside the isolated worktree.
        let wt_repo = Repo::discover(&handle.path).unwrap();
        make_commit(&wt_repo, "fix.rs", "fn fixed() {}\n", "automated fix");

        // Main repo stays on `main` with user's dirty file intact and without `fix.rs`.
        let main_branch = repo
            .git()
            .read_only()
            .args(["branch", "--show-current"])
            .output_string()
            .unwrap();
        assert_eq!(main_branch.trim(), "main");
        assert!(!repo.work_dir.join("fix.rs").exists());
        assert_eq!(
            fs::read_to_string(repo.work_dir.join("dirty.txt")).unwrap(),
            "user work in progress"
        );

        let list = list_worktrees(&repo).unwrap();
        assert_eq!(list.len(), 2);
        assert!(
            list.iter()
                .any(|w| w.branch.as_deref() == Some("flux/task-1"))
        );

        // Remove the worktree cleanly.
        remove_worktree(&repo, &handle.path, true).unwrap();
        assert!(!handle.path.exists());
        let after = list_worktrees(&repo).unwrap();
        assert_eq!(after.len(), 1);
    }

    #[test]
    fn create_unique_worktree_avoids_checked_out_branch_collision() {
        let base = tempfile::tempdir().unwrap();
        let main_dir = base.path().join("repo");
        fs::create_dir_all(&main_dir).unwrap();
        let repo = init_repo(&main_dir);
        make_commit(&repo, "a.txt", "1\n", "init");

        // `main` is checked out in the main repo, so requesting `main` picks `main-2`.
        let wt = create_unique_worktree(&repo, &base.path().join("wt1"), "main", None).unwrap();
        assert_eq!(wt.branch, "main-2");
        remove_worktree(&repo, &wt.path, true).unwrap();
    }

    #[test]
    fn rejects_invalid_branch_and_nested_worktree_and_main_removal() {
        let base = tempfile::tempdir().unwrap();
        let main_dir = base.path().join("repo");
        fs::create_dir_all(&main_dir).unwrap();
        let repo = init_repo(&main_dir);
        make_commit(&repo, "a.txt", "1\n", "init");

        assert!(create_worktree(&repo, &base.path().join("wt"), "--exec=bad", None).is_err());
        assert!(create_worktree(&repo, &main_dir.join("nested"), "ok-branch", None).is_err());
        assert!(remove_worktree(&repo, &repo.work_dir, true).is_err());
    }
}
