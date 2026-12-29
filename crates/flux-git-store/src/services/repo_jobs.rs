//! The bodies of `GitStore`'s background jobs that take several steps (the status with the
//! untracked directories, the ignored set, a HEAD version, rollback, checkout around a stash,
//! deleting a remote branch), the branch of a directory read straight from `.git/HEAD`, and the
//! favorites file. They take data and return data; the store runs them in its background tasks.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};

use flux_git::{
    BlobReader, FileStatus, GitError, Operation, PushProgress, Repo, RepoStatus, RollbackFile,
    StashRequest,
};
use gpui::SharedString;

use crate::model::store::{CheckoutDone, CheckoutMode, CheckoutTarget, branch_from_head};

/// Larger documents get no gutter markers: their HEAD version isn't read.
const MAX_BASE_BYTES: usize = 4 * 1024 * 1024;

/// The ignored files and directories of a repository as absolute paths (none if git fails); runs
/// in the store's background task.
pub(crate) fn read_ignored(repo: &Repo) -> HashSet<PathBuf> {
    if !repo.work_dir.is_dir() {
        return HashSet::new();
    }
    let paths = flux_git::ignored_paths(repo).unwrap_or_default();
    paths
        .iter()
        .map(|path| repo.absolute(path))
        .collect::<HashSet<PathBuf>>()
}

/// What [`read_status`] reads: the status, the untracked directories, the operation in progress
/// and how long it took.
pub(crate) type StatusRead = (RepoStatus, Arc<Vec<PathBuf>>, Operation, Duration);

/// `git status`, the operation in progress and the untracked directories (re-read only when the
/// untracked files changed or on the `first` run), with how long it took; runs in the store's
/// background task.
pub(crate) fn read_status(
    repo: &Repo,
    previous: Arc<RepoStatus>,
    previous_dirs: Arc<Vec<PathBuf>>,
    first: bool,
) -> Result<Option<StatusRead>, GitError> {
    if !repo.work_dir.is_dir() {
        return Ok(None);
    }
    let started = Instant::now();
    let status = flux_git::status(repo)?;
    let operation = flux_git::operation(repo);
    let untracked = |status: &RepoStatus| -> Vec<String> {
        status
            .entries
            .iter()
            .filter(|entry| entry.status == FileStatus::Untracked)
            .map(|entry| entry.path.clone())
            .collect()
    };
    // The untracked directories change only with the untracked files.
    let dirs = if !first && untracked(&status) == untracked(&previous) {
        previous_dirs
    } else {
        let dirs = flux_git::untracked_dirs(repo).unwrap_or_default();
        Arc::new(dirs.iter().map(|dir| repo.absolute(dir)).collect())
    };
    Ok(Some((status, dirs, operation, started.elapsed())))
}

/// The HEAD version of a file (relative path) as text: `None` — not in HEAD, binary, or too large;
/// runs in the store's background task.
pub(crate) fn read_base(blobs: &BlobReader, relative: &str) -> Option<Arc<str>> {
    let content = blobs.read("HEAD", relative).ok().flatten()?;
    if content.len() > MAX_BASE_BYTES || flux_git::is_binary(&content) {
        return None;
    }
    Some(Arc::<str>::from(String::from_utf8_lossy(&content).as_ref()))
}

/// Rolls the files of each repository back to HEAD, stopping at the first error; runs in the
/// store's background task.
pub(crate) fn rollback(
    jobs: Vec<(Repo, Vec<RollbackFile>)>,
    delete_added: bool,
) -> Result<(), GitError> {
    for (repo, files) in jobs {
        flux_git::rollback(&repo, &files, delete_added)?;
    }
    Ok(())
}

/// Checks out `target`: `Smart` stashes local changes first and pops that stash after (back where
/// it was if the checkout fails), `Force` throws them away; runs in `GitStore::run`'s background
/// task.
pub(crate) fn checkout(
    repo: &Repo,
    target: &CheckoutTarget,
    mode: CheckoutMode,
) -> Result<CheckoutDone, GitError> {
    let force = mode == CheckoutMode::Force;
    // The stash this checkout makes, popped exactly (not "the top one": another stash may
    // come meanwhile).
    let stashed = match mode {
        CheckoutMode::Smart => flux_git::stash::stash_push_oid(
            repo,
            &StashRequest {
                message: format!(
                    "Flux: uncommitted changes before checkout of {}",
                    target.name()
                ),
                ..Default::default()
            },
        )?,
        _ => None,
    };
    let done = match target {
        CheckoutTarget::Local(name) | CheckoutTarget::Revision(name) => {
            flux_git::branch::checkout(repo, name, force)
        }
        CheckoutTarget::Remote {
            remote_branch,
            local,
        } => flux_git::branch::checkout_remote(repo, remote_branch, local, force),
    };
    if let Err(err) = done {
        // The checkout didn't happen: the stashed changes go back where they were.
        if let Some(oid) = &stashed {
            flux_git::stash::stash_apply(repo, oid, true, true)?;
        }
        return Err(err);
    }
    let unstash = match stashed {
        Some(oid) => Some((flux_git::stash::stash_apply(repo, &oid, true, false)?, oid)),
        None => None,
    };
    Ok(CheckoutDone { unstash })
}

/// Deletes a branch on its remote ("origin/feature/x"): finds the remote by the name's prefix and
/// pushes the deletion; runs in `GitStore::run_with_progress`'s background task.
pub(crate) fn delete_remote_branch(
    repo: &Repo,
    remote_branch: &str,
    progress: &(dyn Fn(PushProgress) + Sync),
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
            command: "git push --delete".into(),
            message: format!("No remote for {remote_branch}"),
        })?;
    flux_git::branch::delete_remote_branch(
        repo,
        &remote,
        &branch,
        progress,
        &flux_git::Cancel::new(),
    )
}

/// The git branch of a directory, straight from `.git/HEAD` (before the first status): `ref:
/// refs/heads/main` → "main"; a detached HEAD gives the first 7 characters of the hash. A linked
/// worktree (`.git` is a file with `gitdir:`) is also read.
pub fn read_branch(root: &Path) -> Option<SharedString> {
    let git = root.join(".git");
    let dir = if git.is_file() {
        let link = std::fs::read_to_string(&git).ok()?;
        let target = link.strip_prefix("gitdir:")?.trim();
        root.join(target)
    } else {
        git
    };
    let head = std::fs::read_to_string(dir.join("HEAD")).ok()?;
    branch_from_head(&head)
}

/// Where the favorites are kept: `FLUX_GIT_FAVORITES_FILE`, else none in a scenario, else
/// `git-favorites.json` in the support folder; called on the main thread when the store starts.
pub(crate) fn favorites_path() -> Option<PathBuf> {
    let explicit = std::env::var_os("FLUX_GIT_FAVORITES_FILE").filter(|file| !file.is_empty());
    match explicit {
        Some(file) => Some(PathBuf::from(file)),
        None if std::env::var_os("FLUX_SCENARIO").is_some() => None,
        None => flux_platform::paths::support_dir().map(|dir| dir.join("git-favorites.json")),
    }
}

/// The favorites file's text (`None` — not there or unreadable); called on the main thread.
pub(crate) fn read_favorites(path: &Path) -> Option<String> {
    std::fs::read_to_string(path).ok()
}

/// Writes the favorites file through a temporary file (its folder is made first; a failed write
/// leaves the old file); called on the main thread.
pub(crate) fn write_favorites(path: &Path, text: String) {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).ok();
    }
    let temp = path.with_extension("json.flux-tmp");
    if std::fs::write(&temp, text).is_ok() && std::fs::rename(&temp, path).is_err() {
        std::fs::remove_file(&temp).ok();
    }
}

#[test]
fn deleted_worktree_skips_git() {
    let path = std::env::temp_dir().join(format!("flux-missing-tree-{}", std::process::id()));
    let repo = Repo {
        work_dir: path.clone(),
        git_dir: path.join(".git"),
        common_dir: path.join(".git"),
    };
    assert!(matches!(
        read_status(&repo, Default::default(), Default::default(), true),
        Ok(None)
    ));
    assert!(read_ignored(&repo).is_empty());
}
