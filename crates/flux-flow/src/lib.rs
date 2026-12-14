//! Visual workflow automation engine (`flux-flow`, ADR-045).
//!
//! Pure headless execution engine with no UI or async-runtime dependencies (`std::thread` +
//! `futures` channels, matching ADR-019):
//! - [`model`]: declarative JSON workflow graphs (`flows/*.json`, `project-groups.json`).
//! - [`ports`]: host trait interfaces implemented by `flux-app` (limits, country check, agents,
//!   plugin tools, power/thermal/disk, notifications) and deterministic fakes in tests.
//! - [`security`]: Flux-enforced foreign-text taint tracking and sandbox policies.
//! - [`quota`]: per-agent 5h/7d reserve routing, region check, and resource budgets.
//! - [`guards`]: deduplication, self-echo anti-loop, cooldown/streak, stale cutoff, quiet hours.
//! - [`queue`]: context-coalesced pause queue with three pause policies and manual digest.
//! - [`storage`]: atomic flow/group JSON files, 14-day sanitized `flow-runs.jsonl`, and
//!   ChaCha20-Poly1305 encrypted `flow-state.bin` (ADR-042 model).
//! - [`engine`]: [`FlowEngine`] state machine + [`FlowService`] zero-idle-CPU background service.

pub mod engine;
pub mod event;
pub mod guards;
pub mod model;
pub mod ports;
pub mod queue;
pub mod quota;
pub mod schedule;
pub mod security;
pub mod storage;
pub mod template;

pub use engine::{EngineConfig, EngineSnapshot, FlowEngine, FlowService, TriggerSubscription};
pub use event::{
    AgentStepSession, ApprovalResolution, ApprovalSummary, DigestReason, DryRunOptions,
    DryRunReport, EventScope, EventSource, FlowNotification, IngestOutcome, MediaAttachment,
    NotificationKind, PauseReason, RunId, RunIoSnapshot, RunLogEntry, RunStatus, StepIoRecord,
    TraceEvent, TriggerEvent, latest_run_entries,
};
pub use model::{
    AgentCandidate, AgentNodeConfig, AgentSelection, ApprovalConfig, ApprovalMode, Condition, Edge,
    EdgeId, Flow, FlowId, FlowScope, FluxOpConfig, GuardConfig, LayoutPoint, Node, NodeId,
    NodeKind, PausePolicy, PluginActionConfig, ProjectEntry, ProjectGroup, ProjectRouteRule,
    QuietHours, QuotaRouteBranch, QuotaRouterConfig, SandboxProfile, TriggerConfig,
    ValidationError, WorkKind, Zone, ZoneTone,
};
pub use ports::{
    AgentDirectory, AgentRunRequest, AgentRunResult, AgentRunner, Clock, FluxOpRequest,
    FluxOpsHost, HostServices, LimitsProvider, NoopFluxOps, NoopNotifier, Notifier,
    PluginToolCaller, PluginToolOutcome, PluginToolRequest, PowerProvider, PowerState,
    RegionProvider, RegionVerdict, SystemClock, ThermalLevel,
};
pub use queue::{DigestEntry, PausedCheckpoint, QueuedEvent};
pub use quota::ResourceBudgets;
pub use schedule::{
    CronExpr, TIMER_CRON_TRIGGER, TIMER_INTERVAL_TRIGGER, TIMER_PLUGIN_ID, interval_period_secs,
    next_timer_fire, validate_timer_settings,
};
pub use security::{
    ApprovalDecision, ApprovalReason, EffectiveAgentPolicy, RunSecurityContext,
    evaluate_agent_write_tool_call, evaluate_outbound_write, is_git_push_allowed,
    resolve_verified_action_target,
};
pub use storage::{FlowStorage, InFlightRun, PendingApproval, PersistedFlowState};
