use std::path::{Path, PathBuf};

use serde_json::Value;

use crate::api::FluxOpRequest;

/// Executes built-in Flux operations (worktree creation/cleanup, project check commands, etc.).
pub trait FluxOpsHost: Send + Sync {
    fn execute(&self, request: FluxOpRequest) -> Result<Value, String>;

    /// Removes a temporary linked git worktree created during a run when `cleanup_on_finish` is set.
    fn cleanup_worktree(&self, _repo_root: &Path, _worktree_path: &Path) -> Result<(), String> {
        Ok(())
    }

    /// Sweeps orphaned temporary worktree directories on startup that are no longer referenced by
    /// any paused checkpoint or pending approval (crash recovery).
    fn sweep_orphan_worktrees(&self, _referenced_paths: &[PathBuf]) {}
}
