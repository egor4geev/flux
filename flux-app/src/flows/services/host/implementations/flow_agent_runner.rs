#[cfg(feature = "scenario")]
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::Ordering;
use std::time::{Duration, Instant};

use flux_agent::AgentId;
use flux_flow::{AgentRunRequest, AgentRunResult, AgentRunner, RunId};

#[cfg(feature = "scenario")]
use crate::flows::services::host::parse_agent_output;
use crate::flows::services::host::{
    FlowAgentRunner, HostUiCommand, build_cache_dir_for_worktree, is_inside_worktrees_root,
    sandbox_dir_for_flow,
};

/// Polling granularity for cooperative cancellation & timeout checks on worker threads.
pub(in crate::flows::services::host) const CANCEL_POLL: Duration = Duration::from_millis(100);

impl AgentRunner for FlowAgentRunner {
    fn run(&self, request: AgentRunRequest) -> Result<AgentRunResult, String> {
        if request.cancel.load(Ordering::SeqCst) {
            return Err("Automation run cancelled.".into());
        }
        let is_code_write = request.policy.allow_file_edits
            || request.policy.allow_shell_writes
            || request.policy.allow_git_push;

        let (cwd, worktree_root, cargo_target_dir) = if is_code_write {
            // Code-editing runs are ONLY allowed inside a Flux-managed isolated git worktree,
            // never directly in the user's active repository checkout.
            let Some(path) = request.project_path.clone() else {
                return Err(
                    "Code-editing agent nodes require an isolated git worktree. Add a \"Git worktree\" block before this node."
                        .into(),
                );
            };
            if !path.is_dir() {
                return Err(format!(
                    "Worktree folder does not exist: {}",
                    path.display()
                ));
            }
            if !is_inside_worktrees_root(&self.storage_dir, &path) {
                return Err(
                    "Code-editing agent nodes must run inside an isolated git worktree. Add a \"Git worktree\" block before this node."
                        .into(),
                );
            }
            let cache = build_cache_dir_for_worktree(&self.storage_dir, &path).ok();
            (path.clone(), Some(path), cache)
        } else if request.policy.tainted_by_foreign_text || request.project_path.is_none() {
            // Tainted read-only or global runs NEVER inherit the user's open project directory.
            (
                sandbox_dir_for_flow(&self.storage_dir, &request.flow_id)?,
                None,
                None,
            )
        } else {
            let path = request.project_path.clone().expect("checked is_some above");
            if !path.is_dir() {
                return Err(format!("Project folder does not exist: {}", path.display()));
            }
            (path, None, None)
        };

        // Deterministic fake agent for headless UI scenarios (`FLUX_FLOW_FAKE_AGENT=1`).
        #[cfg(feature = "scenario")]
        if let Some(result) = maybe_run_fake_agent(&request, &cwd) {
            return result;
        }

        if self.mirrors.limits_stale_for(request.agent_id.as_str()) {
            let _ = self
                .ui_tx
                .unbounded_send(HostUiCommand::RefreshLimitsIfStale(
                    request.agent_id.as_str().to_string(),
                ));
        }

        let run_id = request.run_id.clone();
        let timeout = request.timeout.max(Duration::from_secs(5));
        let cancel = Arc::clone(&request.cancel);
        // The step's folder goes back with its result: the run log finds its history by it.
        let step_cwd = cwd.clone();
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        if self
            .ui_tx
            .unbounded_send(HostUiCommand::StartAgentRun {
                request: Box::new(request),
                cwd,
                worktree_root,
                cargo_target_dir,
                reply: reply_tx,
            })
            .is_err()
        {
            return Err("Flux is shutting down.".into());
        }

        let deadline = Instant::now() + timeout;
        loop {
            if cancel.load(Ordering::SeqCst) {
                let _ = self
                    .ui_tx
                    .unbounded_send(HostUiCommand::CancelAgentRun(run_id));
                return Err("Automation run cancelled.".into());
            }
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                let _ = self
                    .ui_tx
                    .unbounded_send(HostUiCommand::CancelAgentRun(run_id));
                return Err(format!(
                    "Agent run timed out after {} seconds.",
                    timeout.as_secs()
                ));
            }
            match reply_rx.recv_timeout(remaining.min(CANCEL_POLL)) {
                Ok(result) => {
                    return result.map(|mut result| {
                        result.cwd = Some(step_cwd);
                        result
                    });
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("Agent run aborted before producing a response.".into());
                }
            }
        }
    }

    fn cancel_run(&self, run_id: &RunId) {
        let _ = self
            .ui_tx
            .unbounded_send(HostUiCommand::CancelAgentRun(run_id.clone()));
    }

    fn close_session(&self, agent_id: &AgentId, session_id: &str) {
        let _ = self.ui_tx.unbounded_send(HostUiCommand::CloseSession {
            agent_id: agent_id.clone(),
            session_id: session_id.to_string(),
        });
    }
}

#[cfg(feature = "scenario")]
fn maybe_run_fake_agent(
    request: &AgentRunRequest,
    cwd: &Path,
) -> Option<Result<AgentRunResult, String>> {
    if std::env::var("FLUX_FLOW_FAKE_AGENT").as_deref() != Ok("1") {
        return None;
    }
    let delay_ms: u64 = std::env::var("FLUX_FLOW_FAKE_DELAY_MS")
        .ok()
        .and_then(|v| v.parse().ok())
        .unwrap_or(15);
    let deadline = Instant::now() + Duration::from_millis(delay_ms);
    while Instant::now() < deadline {
        if request.cancel.load(Ordering::SeqCst) {
            return Some(Err("Automation run cancelled.".into()));
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    let reply = std::env::var("FLUX_FLOW_FAKE_REPLY").unwrap_or_else(|_| {
        format!(
            "Draft reply from {} (sandbox: {})",
            request.agent_id.as_str(),
            cwd.file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default()
        )
    });
    let (chosen_branch, structured) = parse_agent_output(&reply, &request.branches);
    Some(Ok(AgentRunResult {
        session_id: request
            .resume_session_id
            .clone()
            .unwrap_or_else(|| format!("fake-sess-{}", request.run_id.as_str())),
        text: reply,
        structured,
        chosen_branch,
        turns_used: 1,
        changed_files: Vec::new(),
        read_foreign_text: false,
        sent_outbound_write: false,
        cwd: Some(cwd.to_path_buf()),
    }))
}
