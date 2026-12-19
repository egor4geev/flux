//! Visual workflow automation engine (`flux-flow`, ADR-045).
//!
//! Pure headless execution engine with no UI or async-runtime dependencies (`std::thread` +
//! `futures` channels, matching ADR-019):
//! - [`model`]: declarative JSON workflow graphs (`flows/*.json`, `project-groups.json`).
//! - `api`: host trait interfaces implemented by `flux-app` (limits, country check, agents,
//!   plugin tools, power/thermal/disk, notifications) and deterministic fakes in tests.
//! - [`security`]: Flux-enforced foreign-text taint tracking and sandbox policies.
//! - [`quota`]: per-agent 5h/7d reserve routing, region check, and resource budgets.
//! - [`guards`]: deduplication, self-echo anti-loop, cooldown/streak, stale cutoff, quiet hours.
//! - [`queue`]: context-coalesced pause queue with three pause policies and manual digest.
//! - [`storage`]: atomic flow/group JSON files, 14-day sanitized `flow-runs.jsonl`, and
//!   ChaCha20-Poly1305 encrypted `flow-state.bin` (ADR-042 model).
//! - [`engine`]: [`FlowEngine`] state machine + [`FlowService`] zero-idle-CPU background service.

/// Contracts: the node configurations, events, runs, snapshots and host ports others use.
mod api;
/// Data and decisions without I/O: the graph, guards, queue, quota, security, schedule, engine.
pub mod model {
    pub mod engine;
    pub mod event;
    pub mod graph;
    pub mod guards;
    pub mod queue;
    pub mod quota;
    pub mod schedule;
    pub mod security;
    pub mod template;

    pub use self::graph::*;
}
/// The outside world: flow files, the run log and the encrypted state on disk.
mod services {
    pub mod storage;
}

pub use api::{
    AgentDirectory, AgentNodeConfig, AgentRunRequest, AgentRunResult, AgentRunner, AgentSelection,
    AgentStepSession, ApprovalConfig, ApprovalMode, ApprovalResolution, ApprovalSummary, Clock,
    Condition, DigestEntry, DigestReason, DryRunOptions, DryRunReport, Edge, EngineSnapshot,
    EventScope, EventSource, FlowNotification, FlowScope, FluxOpConfig, FluxOpRequest, FluxOpsHost,
    GuardConfig, HostServices, IngestOutcome, LayoutPoint, LimitsProvider, MediaAttachment,
    NodeKind, NoopFluxOps, NoopNotifier, NotificationKind, Notifier, PausePolicy, PauseReason,
    PluginActionConfig, PluginToolCaller, PluginToolOutcome, PluginToolRequest, PowerProvider,
    PowerState, ProjectEntry, QueuedEvent, QuotaRouterConfig, RegionProvider, RegionVerdict, RunId,
    RunIoSnapshot, RunLogEntry, RunStatus, SandboxProfile, StepIoRecord, SystemClock, ThermalLevel,
    TraceEvent, TriggerConfig, TriggerEvent, TriggerSubscription, WorkKind, Zone, ZoneTone,
};
pub use model::engine::{EngineConfig, FlowEngine, FlowService};
pub use model::event::latest_run_entries;
pub use model::graph::{
    AgentCandidate, EdgeId, Flow, FlowId, Node, NodeId, ProjectGroup, ProjectRouteRule, QuietHours,
    QuotaRouteBranch, ValidationError,
};
pub use model::queue::PausedCheckpoint;
pub use model::quota::ResourceBudgets;
pub use model::schedule::{
    CronExpr, TIMER_CRON_TRIGGER, TIMER_INTERVAL_TRIGGER, TIMER_PLUGIN_ID, interval_period_secs,
    next_timer_fire, validate_timer_settings,
};
pub use model::security::{
    ApprovalDecision, ApprovalReason, EffectiveAgentPolicy, RunSecurityContext,
    evaluate_agent_write_tool_call, evaluate_outbound_write, is_git_push_allowed,
    resolve_verified_action_target,
};
pub use model::{engine, event, guards, queue, quota, schedule, security, template};
pub use services::storage;
pub use services::storage::{FlowStorage, InFlightRun, PendingApproval, PersistedFlowState};
