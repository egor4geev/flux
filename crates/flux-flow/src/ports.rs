//! Host trait boundaries implemented by `flux-app` (Part 2) and by deterministic fakes in tests.
//!
//! `flux-flow` never depends on `flux-app` or `gpui`: limits (`LatestLimits`), country check
//! (`RegionGuard`), agent sessions (`ClaudeHub` / `ClaudeStore`), plugin tools (`PluginServices`),
//! and sleep/power/thermal state (`app/power.rs`) are all supplied through these traits.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flux_agent::{AgentId, Capabilities, RateLimits};
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::event::{FlowNotification, MediaAttachment, RunId};
use crate::model::{FlowId, FluxOpConfig, NodeId};
use crate::security::EffectiveAgentPolicy;

/// Time source abstraction so tests run deterministically with zero real sleeps.
pub trait Clock: Send + Sync {
    /// Current wall-clock time as seconds since UNIX epoch.
    fn now_unix_secs(&self) -> u64;

    /// Current wall-clock `SystemTime`.
    fn now_system(&self) -> SystemTime {
        UNIX_EPOCH + Duration::from_secs(self.now_unix_secs())
    }

    /// Local `(hour, minute, second)` corresponding to `unix_secs` (for quiet hours).
    fn local_hms(&self, unix_secs: u64) -> (u8, u8, u8) {
        let (_, _, _, h, m, s, _) = self.local_datetime(unix_secs);
        (h as u8, m as u8, s as u8)
    }

    /// Local `(year, month 1..=12, day 1..=31, hour 0..=23, minute 0..=59, second 0..=59, dow 0=Sun..=6=Sat)`.
    fn local_datetime(&self, unix_secs: u64) -> (i64, u32, u32, u32, u32, u32, u8) {
        let secs_i64 = unix_secs.min(i64::MAX as u64) as i64;
        let offset = i64::from(flux_platform::time::local_utc_offset(secs_i64));
        let local = secs_i64.saturating_add(offset);
        let (y, m, d, h, min, s) = flux_platform::time::civil(local);
        let days = local.div_euclid(86_400);
        let dow = (days + 4).rem_euclid(7) as u8;
        (y, m, d, h, min, s, dow)
    }
}

/// Real system clock using `SystemTime::now()` and `flux_platform::time`.
#[derive(Debug, Default, Clone, Copy)]
pub struct SystemClock;

impl Clock for SystemClock {
    fn now_unix_secs(&self) -> u64 {
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs())
    }
}

/// Read-only view of configured agents (mirrors `agent_registry` + `ReadyAgents` in `flux-app`).
pub trait AgentDirectory: Send + Sync {
    /// Whether the agent is enabled in Settings → Agents (`agent_settings(id).enabled`).
    fn is_enabled(&self, agent_id: &AgentId) -> bool;

    /// Whether the agent's CLI is installed and signed in (`ReadyAgents`).
    fn is_ready(&self, agent_id: &AgentId) -> bool;

    /// Capabilities advertised by the agent's factory (history/resume, rate limits, etc.).
    fn capabilities(&self, agent_id: &AgentId) -> Capabilities;

    /// Whether the agent may run private/hidden-chat automation steps (ADR-046).
    fn supports_private_sessions(&self, _agent_id: &AgentId) -> bool {
        true
    }

    /// Current default agent configured in Flux, if enabled and ready.
    fn default_agent(&self) -> Option<AgentId>;
}

/// Subscription quota snapshots (mirrors `LatestLimits` in `flux-app/src/agents/store.rs`).
pub trait LimitsProvider: Send + Sync {
    fn limits_for(&self, agent_id: &AgentId) -> Option<RateLimits>;

    /// Asks for fresh limits of `agents` whose cached ones are old, waiting up to `wait` for
    /// them: a router decides right after. By default there is nothing to refresh.
    fn refresh_stale(&self, _agents: &[AgentId], _wait: Duration) {}
}

/// Region check verdict for an agent (mirrors `RegionGuard::verdict_for` in `flux-app`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum RegionVerdict {
    /// Check is off or the route's country is allowed for this agent.
    Allowed,
    /// Country check is in flight.
    Checking,
    /// Agent is blocked in this country (or country could not be determined).
    Blocked { country: Option<String> },
}

/// Per-agent region policy provider (`RegionGuard` in `flux-app`).
pub trait RegionProvider: Send + Sync {
    fn verdict_for(&self, agent_id: &AgentId) -> RegionVerdict;
}

/// Thermal state of the machine (mirrors macOS `NSProcessInfoThermalState`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ThermalLevel {
    #[default]
    Nominal,
    Fair,
    Serious,
    Critical,
}

/// Current power, thermal, and disk snapshot for resource budgets.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PowerState {
    /// `true` on AC adapter (or desktop), `false` on battery.
    pub on_power: bool,
    pub thermal: ThermalLevel,
    /// Free disk bytes on the target project volume (`None` if unknown).
    pub free_disk_bytes: Option<u64>,
}

impl Default for PowerState {
    fn default() -> Self {
        Self {
            on_power: true,
            thermal: ThermalLevel::Nominal,
            free_disk_bytes: None,
        }
    }
}

/// System power, thermal, disk, and sleep-assertion interface (`app/power.rs` in `flux-app`).
pub trait PowerProvider: Send + Sync {
    fn state(&self) -> PowerState;
    fn set_keep_awake(&self, hold: bool);
}

/// Request passed to [`AgentRunner::run`] to execute an `Agent` workflow node.
#[derive(Debug, Clone)]
pub struct AgentRunRequest {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub agent_id: AgentId,
    /// Optional existing session ID to resume (when `reuse_session` is enabled).
    pub resume_session_id: Option<String>,
    /// Project root directory (or `None` for global chat workflows).
    pub project_path: Option<PathBuf>,
    /// Rendered prompt text.
    pub prompt: String,
    /// Flux-enforced sandbox & permission policy (foreign-text rules already applied).
    pub policy: EffectiveAgentPolicy,
    /// Whether the flow has full autonomy confirmed (needed when evaluating in-session write tools).
    pub flow_full_autonomy_confirmed: bool,
    pub max_turns: u32,
    pub timeout: Duration,
    pub model: Option<String>,
    pub effort: Option<String>,
    /// Named output branches the agent may choose from (e.g. `["reply", "ignore"]`).
    pub branches: Vec<String>,
    /// Cooperative cancellation flag set on kill switch or shutdown.
    pub cancel: Arc<AtomicBool>,
    /// A private run's step (plugin API 0.9): a fresh session that saves nothing to disk, shut
    /// down when the step ends and never offered as the run's chat; an agent that can't run
    /// without saving its conversation fails the step.
    pub private: bool,
    /// Ephemeral RAM-only image attachments from the triggering event (plugin API 0.10).
    pub attachments: Vec<MediaAttachment>,
}

/// Result returned by [`AgentRunner::run`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct AgentRunResult {
    /// Agent session identifier (for "Chat ↗" links and session reuse/reaping).
    pub session_id: String,
    /// Final assistant text reply / draft.
    pub text: String,
    /// Optional structured JSON output (e.g. classifier decision or metadata).
    #[serde(default)]
    pub structured: Value,
    /// Optional named output branch chosen by the agent (must match one of `request.branches`).
    #[serde(default)]
    pub chosen_branch: Option<String>,
    #[serde(default)]
    pub turns_used: u32,
    #[serde(default)]
    pub changed_files: Vec<String>,
    /// True if the agent read external text written by another person during this turn (e.g.
    /// Telegram chat history or Tracker comments via MCP), tainting the run & reusable session.
    #[serde(default)]
    pub read_foreign_text: bool,
    /// True if the agent directly invoked an outbound `write = true` plugin MCP tool during this
    /// turn (counted toward per-target cooldown and `max_streak` anti-loop limits).
    #[serde(default)]
    pub sent_outbound_write: bool,
    /// The folder the agent worked in, filled by the host (the run log keeps it so the step's
    /// history can be read later; agents keep transcripts per working folder).
    #[serde(default)]
    pub cwd: Option<PathBuf>,
}

/// Executes and manages background agent sessions (`ClaudeHub` / `ClaudeStore` in `flux-app`).
pub trait AgentRunner: Send + Sync {
    fn run(&self, request: AgentRunRequest) -> Result<AgentRunResult, String>;

    /// Stops an in-flight run immediately (called by the global kill switch).
    fn cancel_run(&self, _run_id: &RunId) {}

    /// Closes an idle live agent process to free memory (e.g. after 10 min without events).
    /// Its `session_id` may still be resumed later if the agent supports `Capabilities::history`.
    fn close_session(&self, _agent_id: &AgentId, _session_id: &str) {}
}

/// Request passed to [`PluginToolCaller::call_tool`] for a `PluginAction` node.
#[derive(Debug, Clone)]
pub struct PluginToolRequest {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub plugin_id: String,
    pub tool_name: String,
    pub arguments: Value,
    /// Whether the engine has already obtained human approval or verified autonomous execution.
    pub auto_confirm: bool,
    pub cancel: Arc<AtomicBool>,
}

/// Outcome of calling a plugin tool.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum PluginToolOutcome {
    Completed {
        output: Value,
        summary: Option<String>,
        /// True when the returned data contains text authored by another person (taints the run).
        #[serde(default)]
        contains_foreign_text: bool,
    },
    Error(String),
}

/// Invokes plugin `[[tools]]` (`PluginServices` / `plugins::tools` in `flux-app`).
pub trait PluginToolCaller: Send + Sync {
    /// Authoritative manifest lookup: whether `(plugin_id, tool_name)` is declared `write = true`.
    /// Returns `None` if unknown — the engine fails closed and treats unknown tools as `write = true`
    /// so a flow JSON (or AI builder) can never bypass approval by setting `write: false`.
    fn is_write_tool(&self, _plugin_id: &str, _tool_name: &str) -> Option<bool> {
        None
    }

    fn call_tool(&self, request: PluginToolRequest) -> PluginToolOutcome;
}

/// Request passed to [`FluxOpsHost::execute`] for built-in Flux operations (`FluxOp` nodes).
#[derive(Debug, Clone)]
pub struct FluxOpRequest {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub project_path: Option<PathBuf>,
    pub op: FluxOpConfig,
    pub rendered_branch: Option<String>,
    pub tainted_by_foreign_text: bool,
    pub cancel: Arc<AtomicBool>,
}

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

/// No-op [`FluxOpsHost`] used when only core graph routing is needed.
#[derive(Debug, Default)]
pub struct NoopFluxOps;

impl FluxOpsHost for NoopFluxOps {
    fn execute(&self, request: FluxOpRequest) -> Result<Value, String> {
        Ok(serde_json::json!({
            "ok": true,
            "node_id": request.node_id.as_str(),
        }))
    }
}

/// Delivers workflow notifications to Flux's notification center and `flux.remote`.
pub trait Notifier: Send + Sync {
    fn notify(&self, notification: FlowNotification);
}

/// No-op [`Notifier`].
#[derive(Debug, Default)]
pub struct NoopNotifier;

impl Notifier for NoopNotifier {
    fn notify(&self, _notification: FlowNotification) {}
}

/// Bundle of all host services injected into [`crate::engine::FlowEngine`].
#[derive(Clone)]
pub struct HostServices {
    pub clock: Arc<dyn Clock>,
    pub agents: Arc<dyn AgentDirectory>,
    pub limits: Arc<dyn LimitsProvider>,
    pub region: Arc<dyn RegionProvider>,
    pub power: Arc<dyn PowerProvider>,
    pub runner: Arc<dyn AgentRunner>,
    pub tools: Arc<dyn PluginToolCaller>,
    pub flux_ops: Arc<dyn FluxOpsHost>,
    pub notifier: Arc<dyn Notifier>,
}
