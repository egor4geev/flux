//! Host service adapters bridging `flux-flow` ports to `flux-app` (ADR-045, Part 2).
//!
//! Deadlock-avoidance contract:
//! - Read-only providers (`AgentDirectory`, `LimitsProvider`, `RegionProvider`, `PowerProvider`,
//!   `PluginToolCaller::is_write_tool`) read short-lived in-memory mirrors or thread-safe globals
//!   and NEVER synchronously round-trip to the GPUI thread.
//! - Fire-and-forget side effects (`cancel_run`, `close_session`, `notify`, `set_keep_awake`) push
//!   into an unbounded [`HostUiCommand`] channel pumped on the GPUI thread and return immediately.
//! - Blocking worker operations (`AgentRunner::run`, `PluginToolCaller::call_tool`) run on
//!   `flux-flow` worker threads and wait in bounded `recv_timeout` loops checking cooperative
//!   `cancel` flags and timeouts.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use flux_agent::{AgentId, Capabilities, RateLimits};
use flux_flow::{
    AgentDirectory, AgentRunRequest, AgentRunResult, AgentRunner, FlowId, FlowNotification,
    FluxOpConfig, FluxOpRequest, FluxOpsHost, HostServices, LimitsProvider, Notifier,
    PluginToolCaller, PluginToolOutcome, PluginToolRequest, PowerProvider, PowerState,
    RegionProvider, RegionVerdict, RunId, SystemClock,
};
use flux_platform::process::{Background as _, kill_process_group, spawn_process_group};
use futures::channel::mpsc::UnboundedSender;
use serde_json::{Value, json};

use crate::plugins::tools::FlowToolReply;

/// Polling granularity for cooperative cancellation & timeout checks on worker threads.
const CANCEL_POLL: Duration = Duration::from_millis(100);
/// Hard ceiling for a single plugin tool call invoked from a `PluginAction` node.
const PLUGIN_TOOL_TIMEOUT: Duration = Duration::from_secs(60);
/// Limits older than this trigger a non-blocking background probe before starting an agent turn.
const LIMITS_STALE_AFTER: Duration = Duration::from_secs(5 * 60);
/// Maximum bytes kept from stdout/stderr of a `ProjectCheck` command so logs and RAM stay bounded.
const MAX_CHECK_OUTPUT_BYTES: usize = 8 * 1024;

/// Commands sent from `flux-flow` background threads to `FlowsModel` on the GPUI main thread.
pub(crate) enum HostUiCommand {
    SetKeepAwake(bool),
    RefreshLimitsIfStale(String),
    StartAgentRun {
        request: Box<AgentRunRequest>,
        cwd: PathBuf,
        worktree_root: Option<PathBuf>,
        cargo_target_dir: Option<PathBuf>,
        reply: std::sync::mpsc::Sender<Result<AgentRunResult, String>>,
    },
    CancelAgentRun(RunId),
    CloseSession {
        agent_id: AgentId,
        session_id: String,
    },
    StartPluginTool {
        /// The flow whose action block calls: its bindings are the call's grants (API 0.9).
        flow_id: FlowId,
        plugin_id: String,
        tool_name: String,
        arguments: Value,
        auto_confirm: bool,
        started: std::sync::mpsc::Sender<Result<u64, String>>,
        outcome: std::sync::mpsc::Sender<FlowToolReply>,
    },
    CancelPluginTool(u64),
    Notify(FlowNotification),
}

#[derive(Clone, Debug)]
pub(crate) struct AgentMirror {
    pub enabled: bool,
    pub ready: bool,
    pub capabilities: Capabilities,
    pub supports_private_sessions: bool,
}

#[derive(Default)]
struct MirrorState {
    agents: HashMap<String, AgentMirror>,
    default_agent: Option<AgentId>,
    limits: HashMap<String, (Instant, RateLimits)>,
    regions: HashMap<String, RegionVerdict>,
    tool_writes: HashMap<(String, String), bool>,
}

/// Thread-safe snapshot of Flux host state mirrored from GPUI globals onto background threads.
#[derive(Clone, Default)]
pub(crate) struct FlowHostMirrors {
    inner: Arc<RwLock<MirrorState>>,
}

impl FlowHostMirrors {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn update_agents(
        &self,
        agents: HashMap<String, AgentMirror>,
        default_agent: Option<AgentId>,
    ) -> bool {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        let readiness_changed = state.default_agent != default_agent
            || state.agents.len() != agents.len()
            || agents.iter().any(|(id, next)| {
                state
                    .agents
                    .get(id)
                    .is_none_or(|prev| prev.enabled != next.enabled || prev.ready != next.ready)
            });
        state.agents = agents;
        state.default_agent = default_agent;
        readiness_changed
    }

    /// Updates cached limits. Returns `true` when any agent's utilization dropped or reset
    /// (worth waking paused flows).
    pub fn update_limits(&self, next: HashMap<String, (Instant, RateLimits)>) -> bool {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        let mut meaningfully_changed = false;
        for (id, (_, limits)) in &next {
            match state.limits.get(id) {
                None => meaningfully_changed = true,
                Some((_, prev)) => {
                    let prev_5h = prev
                        .five_hour
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    let next_5h = limits
                        .five_hour
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    let prev_7d = prev
                        .seven_day
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    let next_7d = limits
                        .seven_day
                        .as_ref()
                        .map(|w| (w.utilization * 100.0) as i32);
                    if prev_5h != next_5h || prev_7d != next_7d {
                        meaningfully_changed = true;
                    }
                }
            }
        }
        state.limits = next;
        meaningfully_changed
    }

    /// Updates per-agent region verdicts. Returns `true` if any agent's verdict changed.
    pub fn update_regions(&self, next: HashMap<String, RegionVerdict>) -> bool {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        if state.regions == next {
            return false;
        }
        state.regions = next;
        true
    }

    /// Updates authoritative manifest `write = true/false` lookup cache for plugin tools.
    pub fn update_tool_writes(&self, next: HashMap<(String, String), bool>) {
        let mut state = self.inner.write().unwrap_or_else(|p| p.into_inner());
        state.tool_writes = next;
    }

    /// The agent's limits are old (or unknown) and it is enabled and ready to run.
    fn limits_wanted(&self, agent_id: &str) -> bool {
        let ready = {
            let state = self.inner.read().unwrap_or_else(|p| p.into_inner());
            state
                .agents
                .get(agent_id)
                .is_some_and(|a| a.enabled && a.ready)
        };
        ready && self.limits_stale_for(agent_id)
    }

    fn limits_stale_for(&self, agent_id: &str) -> bool {
        let state = self.inner.read().unwrap_or_else(|p| p.into_inner());
        let supports = state
            .agents
            .get(agent_id)
            .is_some_and(|a| a.capabilities.rate_limits);
        if !supports {
            return false;
        }
        state
            .limits
            .get(agent_id)
            .is_none_or(|(at, _)| at.elapsed() > LIMITS_STALE_AFTER)
    }
}

/// Builds the complete [`HostServices`] bundle injected into [`flux_flow::FlowEngine`].
pub(crate) fn build_host_services(
    storage_dir: PathBuf,
    mirrors: FlowHostMirrors,
    ui_tx: UnboundedSender<HostUiCommand>,
) -> HostServices {
    let notifier = Arc::new(FlowNotifier {
        ui_tx: ui_tx.clone(),
    });
    HostServices {
        clock: Arc::new(SystemClock),
        agents: Arc::new(FlowAgentDirectory {
            mirrors: mirrors.clone(),
        }),
        limits: Arc::new(FlowLimitsProvider {
            mirrors: mirrors.clone(),
            ui_tx: ui_tx.clone(),
        }),
        region: Arc::new(FlowRegionProvider {
            mirrors: mirrors.clone(),
        }),
        power: Arc::new(FlowPowerProvider {
            storage_dir: storage_dir.clone(),
            ui_tx: ui_tx.clone(),
        }),
        runner: Arc::new(FlowAgentRunner {
            storage_dir: storage_dir.clone(),
            mirrors: mirrors.clone(),
            ui_tx: ui_tx.clone(),
        }),
        tools: Arc::new(FlowPluginToolCaller {
            mirrors,
            ui_tx: ui_tx.clone(),
        }),
        flux_ops: Arc::new(FlowFluxOps { storage_dir }),
        notifier,
    }
}

struct FlowAgentDirectory {
    mirrors: FlowHostMirrors,
}

impl AgentDirectory for FlowAgentDirectory {
    fn is_enabled(&self, agent_id: &AgentId) -> bool {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .is_some_and(|a| a.enabled)
    }

    fn is_ready(&self, agent_id: &AgentId) -> bool {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .is_some_and(|a| a.ready)
    }

    fn capabilities(&self, agent_id: &AgentId) -> Capabilities {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .map(|a| a.capabilities)
            .unwrap_or_default()
    }

    fn supports_private_sessions(&self, agent_id: &AgentId) -> bool {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .agents
            .get(agent_id.as_str())
            .is_none_or(|a| a.supports_private_sessions)
    }

    fn default_agent(&self) -> Option<AgentId> {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .default_agent
            .clone()
    }
}

struct FlowLimitsProvider {
    mirrors: FlowHostMirrors,
    ui_tx: UnboundedSender<HostUiCommand>,
}

impl LimitsProvider for FlowLimitsProvider {
    fn limits_for(&self, agent_id: &AgentId) -> Option<RateLimits> {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .limits
            .get(agent_id.as_str())
            .map(|(_, limits)| limits.clone())
    }

    fn refresh_stale(&self, agents: &[AgentId], wait: Duration) {
        // Only agents that can run: one signed out never gets fresh limits.
        let stale: Vec<&AgentId> = agents
            .iter()
            .filter(|id| self.mirrors.limits_wanted(id.as_str()))
            .collect();
        if stale.is_empty() {
            return;
        }
        for id in &stale {
            let _ = self
                .ui_tx
                .unbounded_send(HostUiCommand::RefreshLimitsIfStale(id.as_str().to_string()));
        }
        let started = Instant::now();
        while started.elapsed() < wait
            && stale
                .iter()
                .any(|id| self.mirrors.limits_stale_for(id.as_str()))
        {
            std::thread::sleep(Duration::from_millis(200));
        }
    }
}

struct FlowRegionProvider {
    mirrors: FlowHostMirrors,
}

impl RegionProvider for FlowRegionProvider {
    fn verdict_for(&self, agent_id: &AgentId) -> RegionVerdict {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .regions
            .get(agent_id.as_str())
            .cloned()
            .unwrap_or(RegionVerdict::Checking)
    }
}

struct FlowPowerProvider {
    storage_dir: PathBuf,
    ui_tx: UnboundedSender<HostUiCommand>,
}

impl PowerProvider for FlowPowerProvider {
    fn state(&self) -> PowerState {
        PowerState {
            on_power: crate::app::power::state().on_power,
            thermal: crate::app::power::thermal_level(),
            free_disk_bytes: flux_platform::disk::free_disk_bytes(&self.storage_dir),
        }
    }

    fn set_keep_awake(&self, hold: bool) {
        let _ = self.ui_tx.unbounded_send(HostUiCommand::SetKeepAwake(hold));
    }
}

struct FlowAgentRunner {
    storage_dir: PathBuf,
    mirrors: FlowHostMirrors,
    ui_tx: UnboundedSender<HostUiCommand>,
}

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

struct FlowPluginToolCaller {
    mirrors: FlowHostMirrors,
    ui_tx: UnboundedSender<HostUiCommand>,
}

impl PluginToolCaller for FlowPluginToolCaller {
    fn is_write_tool(&self, plugin_id: &str, tool_name: &str) -> Option<bool> {
        self.mirrors
            .inner
            .read()
            .unwrap_or_else(|p| p.into_inner())
            .tool_writes
            .get(&(plugin_id.to_string(), tool_name.to_string()))
            .copied()
    }

    fn call_tool(&self, request: PluginToolRequest) -> PluginToolOutcome {
        if request.cancel.load(Ordering::SeqCst) {
            return PluginToolOutcome::Error("Automation run cancelled.".into());
        }
        #[cfg(feature = "scenario")]
        if let Some(outcome) = maybe_run_fake_plugin_tool(&request) {
            return outcome;
        }
        let (started_tx, started_rx) = std::sync::mpsc::channel();
        let (outcome_tx, outcome_rx) = std::sync::mpsc::channel();
        if self
            .ui_tx
            .unbounded_send(HostUiCommand::StartPluginTool {
                flow_id: request.flow_id,
                plugin_id: request.plugin_id,
                tool_name: request.tool_name,
                arguments: request.arguments,
                auto_confirm: request.auto_confirm,
                started: started_tx,
                outcome: outcome_tx,
            })
            .is_err()
        {
            return PluginToolOutcome::Error("Flux is shutting down.".into());
        }

        let start_deadline = Instant::now() + Duration::from_secs(5);
        let call_id = loop {
            if request.cancel.load(Ordering::SeqCst) {
                return PluginToolOutcome::Error("Automation run cancelled.".into());
            }
            let left = start_deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return PluginToolOutcome::Error("Timed out dispatching plugin tool call.".into());
            }
            match started_rx.recv_timeout(left.min(CANCEL_POLL)) {
                Ok(Ok(id)) => break id,
                Ok(Err(err)) => return PluginToolOutcome::Error(err),
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return PluginToolOutcome::Error("Flux is shutting down.".into());
                }
            }
        };

        let deadline = Instant::now() + PLUGIN_TOOL_TIMEOUT;
        loop {
            if request.cancel.load(Ordering::SeqCst) {
                let _ = self
                    .ui_tx
                    .unbounded_send(HostUiCommand::CancelPluginTool(call_id));
                return PluginToolOutcome::Error("Automation run cancelled.".into());
            }
            let left = deadline.saturating_duration_since(Instant::now());
            if left.is_zero() {
                let _ = self
                    .ui_tx
                    .unbounded_send(HostUiCommand::CancelPluginTool(call_id));
                return PluginToolOutcome::Error("Plugin tool timed out.".into());
            }
            match outcome_rx.recv_timeout(left.min(CANCEL_POLL)) {
                Ok(reply) => {
                    if reply.output.error {
                        return PluginToolOutcome::Error(reply.output.text);
                    }
                    return PluginToolOutcome::Completed {
                        output: json!({
                            "text": reply.output.text,
                            "summary": reply.output.summary,
                            "detail": reply.output.detail,
                        }),
                        summary: reply.output.summary,
                        contains_foreign_text: reply.contains_foreign_text,
                    };
                }
                Err(std::sync::mpsc::RecvTimeoutError::Timeout) => continue,
                Err(std::sync::mpsc::RecvTimeoutError::Disconnected) => {
                    return PluginToolOutcome::Error(
                        "Plugin tool ended without producing a reply.".into(),
                    );
                }
            }
        }
    }
}

struct FlowFluxOps {
    storage_dir: PathBuf,
}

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

fn is_missing_path_inside_worktrees_root(storage_dir: &Path, candidate: &Path) -> bool {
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

pub(crate) fn worktrees_root(storage_dir: &Path) -> PathBuf {
    storage_dir.join("worktrees")
}

pub(crate) fn is_inside_worktrees_root(storage_dir: &Path, candidate: &Path) -> bool {
    let root = worktrees_root(storage_dir);
    let Ok(canon_root) = std::fs::canonicalize(&root) else {
        return false;
    };
    let Ok(canon_candidate) = std::fs::canonicalize(candidate) else {
        return false;
    };
    canon_candidate != canon_root && canon_candidate.starts_with(&canon_root)
}

fn sanitize_path_segment(raw: &str) -> String {
    let cleaned: String = raw
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c
            } else {
                '-'
            }
        })
        .collect();
    let trimmed = cleaned.trim_matches('-');
    if trimmed.is_empty() {
        "run".to_string()
    } else {
        trimmed.chars().take(64).collect()
    }
}

fn fnv1a64(bytes: &[u8]) -> u64 {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for &b in bytes {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    hash
}

pub(crate) fn build_cache_dir_for_worktree(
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

fn read_bounded_tail<R: Read>(mut reader: R, max_bytes: usize) -> String {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    loop {
        match reader.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => {
                buf.extend_from_slice(&chunk[..n]);
                if buf.len() > max_bytes * 2 {
                    let drop_n = buf.len() - max_bytes;
                    buf.drain(..drop_n);
                }
            }
        }
    }
    if buf.len() > max_bytes {
        let drop_n = buf.len() - max_bytes;
        buf.drain(..drop_n);
    }
    String::from_utf8_lossy(&buf).into_owned()
}

fn is_safe_tainted_check_env_var(key: &str) -> bool {
    let upper = key.to_ascii_uppercase();
    matches!(
        upper.as_str(),
        "PATH"
            | "HOME"
            | "USER"
            | "LOGNAME"
            | "SHELL"
            | "LANG"
            | "TMPDIR"
            | "TEMP"
            | "TMP"
            | "TERM"
            | "CARGO_HOME"
            | "RUSTUP_HOME"
            | "CARGO_TARGET_DIR"
            | "SYSTEMROOT"
            | "COMSPEC"
            | "APPDATA"
            | "LOCALAPPDATA"
            | "USERPROFILE"
            | "PATHEXT"
            | "WINDIR"
            | "NODE_ENV"
    ) || upper.starts_with("LC_")
}

fn run_project_check(
    command: &str,
    cwd: &Path,
    cargo_target_dir: Option<&Path>,
    tainted_by_foreign_text: bool,
    timeout: Duration,
    cancel: &std::sync::atomic::AtomicBool,
) -> Result<Value, String> {
    #[cfg(unix)]
    let mut cmd = {
        let mut c = Command::new("/bin/sh");
        c.args(["-c", command]);
        c
    };
    #[cfg(windows)]
    let mut cmd = {
        use std::os::windows::process::CommandExt;
        let mut c = Command::new("cmd");
        c.arg("/C").raw_arg(command);
        c
    };
    cmd.background()
        .current_dir(cwd)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    if tainted_by_foreign_text {
        // Strip ambient API keys / tokens / secrets when running build/test commands on a worktree
        // edited after reading foreign text so build scripts cannot harvest environment credentials.
        let safe_env: Vec<(std::ffi::OsString, std::ffi::OsString)> = std::env::vars_os()
            .filter(|(k, _)| k.to_str().is_some_and(is_safe_tainted_check_env_var))
            .collect();
        cmd.env_clear();
        for (k, v) in safe_env {
            cmd.env(k, v);
        }
    }
    if let Some(target_dir) = cargo_target_dir {
        cmd.env("CARGO_TARGET_DIR", target_dir);
    }

    let mut child = spawn_process_group(&mut cmd)
        .map_err(|err| format!("Failed to start check command: {err}"))?;
    let stdout = child.stdout.take();
    let stderr = child.stderr.take();
    let out_thread = std::thread::spawn(move || {
        stdout
            .map(|r| read_bounded_tail(r, MAX_CHECK_OUTPUT_BYTES))
            .unwrap_or_default()
    });
    let err_thread = std::thread::spawn(move || {
        stderr
            .map(|r| read_bounded_tail(r, MAX_CHECK_OUTPUT_BYTES))
            .unwrap_or_default()
    });

    let deadline = Instant::now() + timeout;
    let status = loop {
        if cancel.load(Ordering::SeqCst) {
            let _ = kill_process_group(&mut child);
            let _ = child.wait();
            let _ = out_thread.join();
            let _ = err_thread.join();
            return Err("Project check cancelled.".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = kill_process_group(&mut child);
                    let _ = child.wait();
                    let _ = out_thread.join();
                    let _ = err_thread.join();
                    return Err(format!(
                        "Project check timed out after {} seconds.",
                        timeout.as_secs()
                    ));
                }
                std::thread::sleep(CANCEL_POLL);
            }
            Err(err) => {
                let _ = kill_process_group(&mut child);
                let _ = out_thread.join();
                let _ = err_thread.join();
                return Err(format!("Failed while waiting for check command: {err}"));
            }
        }
    };

    let stdout_text = out_thread.join().unwrap_or_default();
    let stderr_text = err_thread.join().unwrap_or_default();
    let exit_code = status.code().unwrap_or(-1);
    Ok(json!({
        "ok": status.success(),
        "exit_code": exit_code,
        "stdout": stdout_text,
        "stderr": stderr_text,
        "command": command,
    }))
}

struct FlowNotifier {
    ui_tx: UnboundedSender<HostUiCommand>,
}

impl Notifier for FlowNotifier {
    fn notify(&self, notification: FlowNotification) {
        let _ = self
            .ui_tx
            .unbounded_send(HostUiCommand::Notify(notification));
    }
}

/// Ensures an isolated, empty working directory `<storage_dir>/sandbox/<flow_id>` exists for
/// tainted or global runs so the agent never inspects the user's open project files.
pub(crate) fn sandbox_dir_for_flow(
    storage_dir: &Path,
    flow_id: &FlowId,
) -> Result<PathBuf, String> {
    let dir = storage_dir.join("sandbox").join(flow_id.as_str());
    std::fs::create_dir_all(&dir).map_err(|err| {
        format!(
            "Failed to create flow sandbox folder {}: {err}",
            dir.display()
        )
    })?;
    Ok(dir)
}

/// Formats the final prompt sent to an automated agent turn, appending a strict branch-selection
/// footer only when `branches` is non-empty.
pub(crate) fn build_agent_prompt(prompt: &str, branches: &[String]) -> String {
    if branches.is_empty() {
        return prompt.to_string();
    }
    let choices = branches
        .iter()
        .map(|b| format!("\"{b}\""))
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "{prompt}\n\nEnd your response with a fenced JSON block specifying the chosen branch from [{choices}]:\n```json\n{{\"branch\": \"<one of the allowed branches>\"}}\n```"
    )
}

/// Extracts an optional `chosen_branch` (validated against `allowed_branches`) and structured JSON
/// object from an assistant reply (either a fenced ```` ```json ```` block or a raw JSON object).
pub(crate) fn parse_agent_output(
    text: &str,
    allowed_branches: &[String],
) -> (Option<String>, Value) {
    let mut parsed_json = Value::Null;
    // Scan fenced ```json blocks from last to first so the final routing block wins.
    let mut search = text;
    let mut blocks = Vec::new();
    while let Some(start) = search.find("```json") {
        let after = &search[start + 7..];
        let body_start = after.find('\n').map_or(0, |i| i + 1);
        let rest = &after[body_start..];
        if let Some(end) = rest.find("```") {
            blocks.push(rest[..end].trim());
            search = &rest[end + 3..];
        } else {
            break;
        }
    }
    for block in blocks.into_iter().rev() {
        if let Ok(val) = serde_json::from_str::<Value>(block) {
            parsed_json = val;
            break;
        }
    }
    if parsed_json.is_null() {
        let trimmed = text.trim();
        if trimmed.starts_with('{')
            && trimmed.ends_with('}')
            && let Ok(val) = serde_json::from_str::<Value>(trimmed)
        {
            parsed_json = val;
        }
    }
    let chosen_branch = parsed_json
        .get("branch")
        .and_then(Value::as_str)
        .filter(|b| allowed_branches.is_empty() || allowed_branches.iter().any(|a| a == b))
        .map(str::to_string);
    (chosen_branch, parsed_json)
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

#[cfg(feature = "scenario")]
fn maybe_run_fake_plugin_tool(request: &PluginToolRequest) -> Option<PluginToolOutcome> {
    if std::env::var("FLUX_FLOW_FAKE_AGENT").as_deref() != Ok("1") {
        return None;
    }
    Some(PluginToolOutcome::Completed {
        output: json!({
            "ok": true,
            "plugin": request.plugin_id,
            "tool": request.tool_name,
            "arguments": request.arguments,
        }),
        summary: Some(format!(
            "Sent via {}::{}",
            request.plugin_id, request.tool_name
        )),
        contains_foreign_text: false,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_fenced_and_raw_branch_json_safely() {
        let allowed = vec!["reply".into(), "ignore".into()];
        let text = "Looks urgent.\n```json\n{\"branch\": \"reply\", \"confidence\": 0.9}\n```";
        let (branch, structured) = parse_agent_output(text, &allowed);
        assert_eq!(branch.as_deref(), Some("reply"));
        assert_eq!(structured["confidence"], 0.9);

        // Unknown branch is rejected even if JSON is valid.
        let bad = "```json\n{\"branch\": \"delete_everything\"}\n```";
        let (branch, _) = parse_agent_output(bad, &allowed);
        assert_eq!(branch, None);

        // Raw top-level JSON works too.
        let raw = r#"{"branch":"ignore"}"#;
        let (branch, _) = parse_agent_output(raw, &allowed);
        assert_eq!(branch.as_deref(), Some("ignore"));
    }

    #[test]
    fn sandbox_dir_isolates_per_flow_id() {
        let dir =
            std::env::temp_dir().join(format!("flux-flow-sandbox-test-{}", std::process::id()));
        let path = sandbox_dir_for_flow(&dir, &FlowId::from("telegram-responder")).unwrap();
        assert!(path.is_dir());
        assert_eq!(path, dir.join("sandbox").join("telegram-responder"));
        let _ = std::fs::remove_dir_all(&dir);
    }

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
