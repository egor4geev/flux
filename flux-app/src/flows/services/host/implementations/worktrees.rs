use std::path::{Path, PathBuf};

use crate::flows::model::host::{fnv1a64, worktrees_root};

pub(in crate::flows::services::host) fn is_missing_path_inside_worktrees_root(
    storage_dir: &Path,
    candidate: &Path,
) -> bool {
    let root = worktrees_root(storage_dir);
    let Ok(canon_root) = std::fs::canonicalize(&root) else {
        return false;
    };
    let mut normalized = PathBuf::new();
    for comp in candidate.components() {
        match comp {
            std::path::Component::CurDir => {}
            std::path::Component::ParentDir => {
                if !normalized.pop() {
                    return false;
                }
            }
            other => normalized.push(other),
        }
    }
    let mut probe = normalized.as_path();
    let mut tail = Vec::new();
    let resolved = loop {
        if let Ok(canon) = std::fs::canonicalize(probe) {
            let mut full = canon;
            for seg in tail.into_iter().rev() {
                full.push(seg);
            }
            break full;
        }
        let Some(name) = probe.file_name() else {
            return false;
        };
        tail.push(name.to_os_string());
        let Some(parent) = probe.parent() else {
            return false;
        };
        probe = parent;
    };
    resolved != canon_root && resolved.starts_with(&canon_root)
}

pub(in crate::flows::services::host) fn is_inside_worktrees_root(
    storage_dir: &Path,
    candidate: &Path,
) -> bool {
    let root = worktrees_root(storage_dir);
    let Ok(canon_root) = std::fs::canonicalize(&root) else {
        return false;
    };
    let Ok(canon_candidate) = std::fs::canonicalize(candidate) else {
        return false;
    };
    canon_candidate != canon_root && canon_candidate.starts_with(&canon_root)
}

pub(in crate::flows::services::host) fn build_cache_dir_for_worktree(
    storage_dir: &Path,
    worktree_path: &Path,
) -> Result<PathBuf, String> {
    // Key the shared build cache by the repository's common `.git` directory (`--git-common-dir`)
    // so every linked worktree of the same repository shares ONE `CARGO_TARGET_DIR` without
    // touching the user's open `target/`.
    let key_path = flux_git::common_git_dir(worktree_path).unwrap_or_else(|| {
        std::fs::canonicalize(worktree_path).unwrap_or_else(|_| worktree_path.to_path_buf())
    });
    let digest = fnv1a64(key_path.to_string_lossy().as_bytes());
    let dir = storage_dir
        .join("build-cache")
        .join(format!("{digest:016x}"));
    std::fs::create_dir_all(&dir).map_err(|err| {
        format!(
            "Failed to create shared build cache folder {}: {err}",
            dir.display()
        )
    })?;
    Ok(dir)
}
