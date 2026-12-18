use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::time::Duration;

use flux_flow::{FluxOpConfig, FluxOpRequest, FluxOpsHost};
use serde_json::{Value, json};

use crate::flows::services::host::{
    FlowFluxOps, build_cache_dir_for_worktree, is_inside_worktrees_root,
    is_missing_path_inside_worktrees_root, run_project_check, sanitize_path_segment,
    worktrees_root,
};

impl FluxOpsHost for FlowFluxOps {
    fn execute(&self, request: FluxOpRequest) -> Result<Value, String> {
        if request.cancel.load(Ordering::SeqCst) {
            return Err("Automation run cancelled.".into());
        }
        match request.op {
            FluxOpConfig::GitWorktree { .. } => {
                let Some(project_path) = request.project_path.as_deref() else {
                    return Err("Git worktree requires a project or project group scope.".into());
                };
                if !project_path.is_dir() {
                    return Err(format!(
                        "Project folder does not exist: {}",
                        project_path.display()
                    ));
                }
                let repo = flux_git::Repo::discover(project_path)
                    .ok_or_else(|| format!("Not a git repository: {}", project_path.display()))?;
                let raw_branch = request
                    .rendered_branch
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                    .unwrap_or_else(|| format!("flow/{}", request.run_id.as_str()));
                let branch = flux_git::sanitize_branch_name(&raw_branch);
                let target_dir = worktrees_root(&self.storage_dir)
                    .join(sanitize_path_segment(request.flow_id.as_str()))
                    .join(sanitize_path_segment(request.run_id.as_str()));
                if let Some(parent) = target_dir.parent() {
                    std::fs::create_dir_all(parent).map_err(|err| {
                        format!(
                            "Failed to create worktree folder {}: {err}",
                            parent.display()
                        )
                    })?;
                }
                let handle = flux_git::create_unique_worktree(&repo, &target_dir, &branch, None)
                    .map_err(|err| format!("Failed to create git worktree: {err}"))?;
                Ok(json!({
                    "ok": true,
                    "worktree_path": handle.path.display().to_string(),
                    "branch": handle.branch,
                    "repo_root": repo.work_dir.display().to_string(),
                    "created_branch": handle.created_branch,
                }))
            }
            FluxOpConfig::ProjectCheck {
                command,
                timeout_secs,
            } => {
                let cmd_text = command.trim();
                if cmd_text.is_empty() {
                    return Err("Project check command cannot be empty.".into());
                }
                let Some(cwd) = request.project_path.as_deref() else {
                    return Err(
                        "Project check requires a project, project group, or worktree folder."
                            .into(),
                    );
                };
                if !cwd.is_dir() {
                    return Err(format!(
                        "Project check folder does not exist: {}",
                        cwd.display()
                    ));
                }
                let cache_dir = if is_inside_worktrees_root(&self.storage_dir, cwd) {
                    build_cache_dir_for_worktree(&self.storage_dir, cwd).ok()
                } else {
                    None
                };
                let timeout = Duration::from_secs(timeout_secs.clamp(5, 3600));
                run_project_check(
                    cmd_text,
                    cwd,
                    cache_dir.as_deref(),
                    request.tainted_by_foreign_text,
                    timeout,
                    &request.cancel,
                )
            }
            _ => Err(format!(
                "Unsupported built-in operation on node '{}'.",
                request.node_id.as_str()
            )),
        }
    }

    fn cleanup_worktree(&self, repo_root: &Path, worktree_path: &Path) -> Result<(), String> {
        let managed = is_inside_worktrees_root(&self.storage_dir, worktree_path);
        let missing_inside_root = !worktree_path.exists()
            && is_missing_path_inside_worktrees_root(&self.storage_dir, worktree_path);
        if !managed && !missing_inside_root {
            return Err(format!(
                "Refusing to delete worktree outside Flux storage: {}",
                worktree_path.display()
            ));
        }
        let repo = flux_git::Repo::discover(repo_root).ok_or_else(|| {
            format!(
                "Repository not found for worktree cleanup: {}",
                repo_root.display()
            )
        })?;
        if worktree_path.exists() {
            flux_git::remove_worktree(&repo, worktree_path, true)
                .map_err(|err| format!("Failed to remove worktree: {err}"))?;
        } else {
            let _ = flux_git::prune_worktrees(&repo);
        }
        if let Some(parent) = worktree_path.parent()
            && parent != worktrees_root(&self.storage_dir)
        {
            let _ = std::fs::remove_dir(parent);
        }
        Ok(())
    }

    fn sweep_orphan_worktrees(&self, referenced_paths: &[PathBuf]) {
        let root = worktrees_root(&self.storage_dir);
        let Ok(flow_dirs) = std::fs::read_dir(&root) else {
            return;
        };
        let referenced: Vec<PathBuf> = referenced_paths
            .iter()
            .map(|p| std::fs::canonicalize(p).unwrap_or_else(|_| p.clone()))
            .collect();
        for flow_entry in flow_dirs.flatten() {
            let flow_dir = flow_entry.path();
            if !flow_dir.is_dir() {
                continue;
            }
            let Ok(run_dirs) = std::fs::read_dir(&flow_dir) else {
                continue;
            };
            for run_entry in run_dirs.flatten() {
                let wt_dir = run_entry.path();
                if !wt_dir.is_dir() || !is_inside_worktrees_root(&self.storage_dir, &wt_dir) {
                    continue;
                }
                let canon = std::fs::canonicalize(&wt_dir).unwrap_or_else(|_| wt_dir.clone());
                if referenced.iter().any(|r| r == &canon) {
                    continue;
                }
                if let Some(common_git) = flux_git::common_git_dir(&wt_dir)
                    && let Some(repo_parent) = common_git.parent()
                    && let Some(repo) = flux_git::Repo::discover(repo_parent)
                {
                    let _ = flux_git::remove_worktree(&repo, &wt_dir, true);
                }
                if wt_dir.exists() {
                    let _ = std::fs::remove_dir_all(&wt_dir);
                }
            }
            let _ = std::fs::remove_dir(&flow_dir);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_flow::{FlowId, RunId};
    use std::process::Command;
    use std::sync::Arc;

    #[test]
    fn flow_flux_ops_creates_checks_and_cleans_up_worktree_safely() {
        let base = std::env::temp_dir().join(format!("flux-flow-ops-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let repo_dir = base.join("repo");
        let storage_dir = base.join("storage");
        std::fs::create_dir_all(&repo_dir).unwrap();
        std::fs::create_dir_all(&storage_dir).unwrap();

        let git = |args: &[&str]| {
            let status = Command::new("git")
                .args(args)
                .current_dir(&repo_dir)
                .env("GIT_AUTHOR_NAME", "Flux Test")
                .env("GIT_AUTHOR_EMAIL", "test@flux.local")
                .env("GIT_COMMITTER_NAME", "Flux Test")
                .env("GIT_COMMITTER_EMAIL", "test@flux.local")
                .status()
                .unwrap();
            assert!(status.success(), "git {args:?} failed");
        };
        git(&["init", "-b", "main"]);
        std::fs::write(repo_dir.join("README.md"), "hello\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "-m", "init"]);

        let ops = FlowFluxOps {
            storage_dir: storage_dir.clone(),
        };
        let cancel = Arc::new(std::sync::atomic::AtomicBool::new(false));

        let wt_out = ops
            .execute(FluxOpRequest {
                run_id: RunId::new("run-wt-1"),
                flow_id: FlowId::from("code-flow"),
                node_id: flux_flow::NodeId::from("wt"),
                project_path: Some(repo_dir.clone()),
                op: FluxOpConfig::GitWorktree {
                    branch_template: "flow/task-1".into(),
                    cleanup_on_finish: true,
                },
                rendered_branch: Some("flow/task-1".into()),
                tainted_by_foreign_text: false,
                cancel: Arc::clone(&cancel),
            })
            .unwrap();
        let wt_path = PathBuf::from(wt_out["worktree_path"].as_str().unwrap());
        assert!(wt_path.is_dir());
        assert!(is_inside_worktrees_root(&storage_dir, &wt_path));
        assert!(!is_inside_worktrees_root(&storage_dir, &repo_dir));

        // ProjectCheck runs inside worktree and receives shared CARGO_TARGET_DIR.
        let ok_cmd = if cfg!(windows) {
            "echo %CARGO_TARGET_DIR%"
        } else {
            "printf '%s' \"$CARGO_TARGET_DIR\""
        };
        let check_ok = ops
            .execute(FluxOpRequest {
                run_id: RunId::new("run-wt-1"),
                flow_id: FlowId::from("code-flow"),
                node_id: flux_flow::NodeId::from("chk"),
                project_path: Some(wt_path.clone()),
                op: FluxOpConfig::ProjectCheck {
                    command: ok_cmd.into(),
                    timeout_secs: 30,
                },
                rendered_branch: None,
                tainted_by_foreign_text: false,
                cancel: Arc::clone(&cancel),
            })
            .unwrap();
        assert_eq!(check_ok["ok"], true);
        assert!(
            check_ok["stdout"].as_str().unwrap().contains("build-cache"),
            "worktree ProjectCheck must set shared CARGO_TARGET_DIR build cache"
        );

        // Failing command returns ok: false and non-zero exit code.
        let fail_cmd = if cfg!(windows) { "exit /B 7" } else { "exit 7" };
        let check_fail = ops
            .execute(FluxOpRequest {
                run_id: RunId::new("run-wt-1"),
                flow_id: FlowId::from("code-flow"),
                node_id: flux_flow::NodeId::from("chk"),
                project_path: Some(wt_path.clone()),
                op: FluxOpConfig::ProjectCheck {
                    command: fail_cmd.into(),
                    timeout_secs: 30,
                },
                rendered_branch: None,
                tainted_by_foreign_text: false,
                cancel: Arc::clone(&cancel),
            })
            .unwrap();
        assert_eq!(check_fail["ok"], false);
        assert_eq!(check_fail["exit_code"], 7);

        // Cleanup refuses paths outside Flux worktrees root.
        assert!(ops.cleanup_worktree(&repo_dir, &repo_dir).is_err());

        // Cleanup removes the managed worktree cleanly.
        ops.cleanup_worktree(&repo_dir, &wt_path).unwrap();
        assert!(!wt_path.exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
