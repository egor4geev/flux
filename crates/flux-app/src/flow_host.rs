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
use std::path::{Path, PathBuf};
use std::sync::atomic::Ordering;
use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use flux_agent::{AgentId, Capabilities, RateLimits};
use flux_flow::{
    AgentDirectory, AgentRunRequest, AgentRunResult, AgentRunner, FlowId, FlowNotification,
    FluxOpRequest, FluxOpsHost, HostServices, LimitsProvider, Notifier, PluginToolCaller,
    PluginToolOutcome, PluginToolRequest, PowerProvider, PowerState, RegionProvider, RegionVerdict,
    RunId, SystemClock,
};
use futures::channel::mpsc::UnboundedSender;
use serde_json::{Value, json};

use crate::plugin_tools::FlowToolReply;

/// Polling granularity for cooperative cancellation & timeout checks on worker threads.
const CANCEL_POLL: Duration = Duration::from_millis(100);
/// Hard ceiling for a single plugin tool call invoked from a `PluginAction` node.
const PLUGIN_TOOL_TIMEOUT: Duration = Duration::from_secs(60);
/// Limits older than this trigger a non-blocking background probe before starting an agent turn.
const LIMITS_STALE_AFTER: Duration = Duration::from_secs(5 * 60);

/// Commands sent from `flux-flow` background threads to `FlowsModel` on the GPUI main thread.
pub(crate) enum HostUiCommand {
    SetKeepAwake(bool),
    RefreshLimitsIfStale(String),
    StartAgentRun {
        request: Box<AgentRunRequest>,
        cwd: PathBuf,
        reply: std::sync::mpsc::Sender<Result<AgentRunResult, String>>,
    },
    CancelAgentRun(RunId),
    CloseSession {
        agent_id: AgentId,
        session_id: String,
    },
    StartPluginTool {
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
        }),
        region: Arc::new(FlowRegionProvider {
            mirrors: mirrors.clone(),
        }),
        power: Arc::new(FlowPowerProvider {
            ui_tx: ui_tx.clone(),
        }),
        runner: Arc::new(FlowAgentRunner {
            storage_dir,
            mirrors: mirrors.clone(),
            ui_tx: ui_tx.clone(),
        }),
        tools: Arc::new(FlowPluginToolCaller {
            mirrors,
            ui_tx: ui_tx.clone(),
        }),
        flux_ops: Arc::new(FlowFluxOps),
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
    ui_tx: UnboundedSender<HostUiCommand>,
}

impl PowerProvider for FlowPowerProvider {
    fn state(&self) -> PowerState {
        PowerState {
            on_power: crate::power::state().on_power,
            thermal: crate::power::thermal_level(),
            // Disk space checks belong to Part 4 (git worktree code runs).
            free_disk_bytes: None,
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
        // Part 2 is strictly read-only for flow agent nodes (worktree editing ships in Part 4).
        if request.policy.allow_file_edits
            || request.policy.allow_shell_writes
            || request.policy.allow_git_push
        {
            return Err(
                "Code editing in an isolated worktree is not yet available in this preview.".into(),
            );
        }

        // Tainted or global runs NEVER inherit the user's open project directory.
        let cwd = if request.policy.tainted_by_foreign_text || request.project_path.is_none() {
            sandbox_dir_for_flow(&self.storage_dir, &request.flow_id)?
        } else {
            let path = request.project_path.clone().expect("checked is_some above");
            if !path.is_dir() {
                return Err(format!("Project folder does not exist: {}", path.display()));
            }
            path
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
        let (reply_tx, reply_rx) = std::sync::mpsc::channel();
        if self
            .ui_tx
            .unbounded_send(HostUiCommand::StartAgentRun {
                request: Box::new(request),
                cwd,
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
                Ok(result) => return result,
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

struct FlowFluxOps;

impl FluxOpsHost for FlowFluxOps {
    fn execute(&self, request: FluxOpRequest) -> Result<Value, String> {
        Err(format!(
            "Built-in code operation on node '{}' is not yet available in this preview.",
            request.node_id.as_str()
        ))
    }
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
}
