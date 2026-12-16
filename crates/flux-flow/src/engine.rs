//! Core workflow execution engine (`FlowEngine`) and zero-idle-CPU background service
//! (`FlowService`) built on standard OS threads and `futures` channels (no tokio, ADR-019 / ADR-045).

use std::collections::{BTreeMap, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, PoisonError};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use flux_agent::AgentId;
use futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use serde_json::{Value, json};

use crate::event::{
    AgentStepSession, ApprovalResolution, ApprovalSummary, DigestReason, DryRunOptions,
    DryRunReport, EventScope, FlowNotification, IngestOutcome, NotificationKind, PauseReason,
    RunId, RunIoSnapshot, RunLogEntry, RunStatus, StepIoRecord, TraceEvent, TriggerEvent,
    latest_run_entries, safe_summary,
};
use crate::guards::{
    GuardOutcome, GuardReject, evaluate_guard, is_stale_on_arrival, resolve_context_key,
};
use crate::model::{
    AgentCandidate, AgentNodeConfig, AgentSelection, EdgeId, Flow, FlowId, FlowScope, FluxOpConfig,
    GuardConfig, Node, NodeId, NodeKind, PausePolicy, ProjectGroup, QuotaRouterConfig,
    SandboxProfile, TriggerConfig, WorkKind,
};
use crate::ports::{
    AgentDirectory, AgentRunRequest, FluxOpRequest, HostServices, PluginToolOutcome,
    PluginToolRequest, ThermalLevel,
};
use crate::queue::{
    DEFAULT_MAX_DIGEST_ENTRIES, DEFAULT_MAX_QUEUE_PER_FLOW, DigestEntry, EnqueueResult,
    PausedCheckpoint, QueuedEvent, STALE_RETRY_BACKOFF_SECS,
};
use crate::quota::{
    ActiveCounts, QuotaDecision, ResourceBudgets, check_system_resources, evaluate_quota_router,
    select_candidate_agent,
};
use crate::schedule::{TIMER_PLUGIN_ID, next_timer_fire};
use crate::security::{
    ApprovalDecision, ApprovedDraftGrant, RunSecurityContext, effective_agent_policy,
    evaluate_outbound_write, resolve_verified_action_target,
};
use crate::storage::{
    ApprovalResumePoint, FlowStorage, InFlightRun, PendingApproval, PersistedFlowState,
};
use crate::template::{lookup_path, render_json, render_str};

/// Defense-in-depth limit on steps executed in a single run even for validated acyclic graphs.
const MAX_STEPS_PER_RUN: usize = 64;
/// How long a limits router waits for fresh limits of its agents before choosing.
const ROUTER_LIMITS_WAIT: Duration = Duration::from_secs(8);

/// Default number of recent runs whose full step I/O is kept in RAM for the Inspector "Data" tab.
pub const DEFAULT_MAX_IO_HISTORY: usize = 100;

/// Default 5h reserve used when an `Agent` node runs without an upstream `QuotaRouter`.
const DEFAULT_STANDALONE_RESERVE_5H_PCT: u8 = 20;

/// Default approval expiration for `QueueAndRun` flows (24 hours) so very old drafts don't send
/// days later; `WaitUntilStaleThenDigest` flows use their `max_wait_secs` (default 30 min).
const DEFAULT_APPROVAL_TTL_SECS: u64 = 24 * 3600;

/// Minimum sleep floor in [`FlowService`] when a wake tick launched zero runs to guarantee zero
/// busy-spin even under unusual clock/DST transitions.
const SERVICE_SPIN_FLOOR: Duration = Duration::from_secs(1);

/// Configuration knobs for [`FlowEngine`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EngineConfig {
    pub budgets: ResourceBudgets,
    pub max_queue_per_flow: usize,
    pub max_digest_entries: usize,
    pub max_io_history: usize,
}

impl Default for EngineConfig {
    fn default() -> Self {
        Self {
            budgets: ResourceBudgets::default(),
            max_queue_per_flow: DEFAULT_MAX_QUEUE_PER_FLOW,
            max_digest_entries: DEFAULT_MAX_DIGEST_ENTRIES,
            max_io_history: DEFAULT_MAX_IO_HISTORY,
        }
    }
}

/// An active trigger subscription advertised to plugins so idle plugins emit nothing unless an
/// enabled flow actually listens to their trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerSubscription {
    pub plugin_id: String,
    pub trigger_id: String,
    pub settings: Value,
}

/// Read-only point-in-time snapshot of engine state for UI panels (Pulse, sidebar, badges).
#[derive(Debug, Clone)]
pub struct EngineSnapshot {
    pub kill_switch: bool,
    pub keep_awake_held: bool,
    pub active_runs: usize,
    pub active_code_runs: usize,
    pub active_flow_ids: Vec<FlowId>,
    pub flows: Vec<Flow>,
    pub project_groups: Vec<ProjectGroup>,
    /// The approvals for the Pulse, the counts and remote watchers: private ones are not here.
    pub pending_approvals: Vec<ApprovalSummary>,
    /// Private runs' approvals (plugin API 0.9): the app delivers each to its plugin only.
    pub private_approvals: Vec<ApprovalSummary>,
    pub paused_queue: Vec<QueuedEvent>,
    pub digest: Vec<DigestEntry>,
}

#[derive(Debug, Clone)]
struct TrackedSession {
    agent_id: AgentId,
    session_id: String,
    last_used_unix: u64,
    live: bool,
    resumable: bool,
    /// Monotonic taint flag: once foreign text entered this session, any future run resuming it
    /// inherits the taint.
    tainted: bool,
}

#[derive(Debug, Clone)]
struct ActiveRunEntry {
    flow_id: FlowId,
    context_key: String,
    work_kind: WorkKind,
    cancel: Arc<AtomicBool>,
}

#[derive(Default)]
struct ActiveRunsState {
    runs: HashMap<RunId, ActiveRunEntry>,
    /// Prevents two concurrent runs on the same `(flow_id, context_key)` (chat or task).
    contexts: HashSet<(FlowId, String)>,
}

enum AdmitError {
    ConcurrencyLimit(WorkKind),
    ContextBusy,
}

struct EngineState {
    flows: BTreeMap<FlowId, Flow>,
    project_groups: Vec<ProjectGroup>,
    persisted: PersistedFlowState,
    /// Monotonically incremented on every `persisted` mutation so an older snapshot on a slower
    /// thread can never overwrite a newer state on disk.
    generation: u64,
    io_history: VecDeque<RunIoSnapshot>,
    reusable_sessions: HashMap<(FlowId, NodeId, String), TrackedSession>,
    /// Last firing (or enable-time seed) unix timestamp for each native `flux.timer` trigger node.
    timer_last_fire: HashMap<(FlowId, NodeId), u64>,
    keep_awake_held: bool,
}

impl EngineState {
    /// The state to write to disk: private runs' approvals, queued events and in-flight markers
    /// stay in memory only (plugin API 0.9), so a private target's work ends when Flux quits.
    fn snapshot_for_save(&mut self) -> (PersistedFlowState, u64) {
        self.generation = self.generation.saturating_add(1);
        let mut snapshot = self.persisted.clone();
        let flows = &self.flows;
        let private = |flow_id: &FlowId, event: &TriggerEvent| {
            flows
                .get(flow_id)
                .is_some_and(|flow| is_private_run(flow, event))
                || event.scope == EventScope::Private
        };
        snapshot.pending_approvals.retain(|p| !p.summary.private);
        snapshot
            .in_flight
            .retain(|run| !private(&run.flow_id, &run.event));
        snapshot
            .paused_queue
            .retain(|item| !private(&item.flow_id, &item.latest_event));
        (snapshot, self.generation)
    }
}

type WakeHook = Arc<dyn Fn() + Send + Sync>;

/// Core automation engine independent of UI and async runtimes.
///
/// All blocking external operations (`AgentRunner`, `PluginToolCaller`, `FluxOpsHost`, `Notifier`)
/// execute strictly outside internal mutexes so concurrent runs and kill-switch cancellation never
/// deadlock or block UI queries.
pub struct FlowEngine {
    storage: FlowStorage,
    host: HostServices,
    config: EngineConfig,
    state: Mutex<EngineState>,
    active_runs: Mutex<ActiveRunsState>,
    trace_subs: Mutex<Vec<UnboundedSender<TraceEvent>>>,
    wake_hook: Mutex<Option<WakeHook>>,
}

impl FlowEngine {
    /// Opens or creates an engine backed by `storage` and `host`.
    /// Loads existing `flows/*.json`, `project-groups.json`, and encrypted `flow-state.bin`,
    /// moves any interrupted `in_flight` runs from a prior crash into the digest, prunes
    /// `flow-runs.jsonl` entries older than 14 days, and syncs the sleep assertion.
    pub fn open(
        storage: FlowStorage,
        host: HostServices,
        config: EngineConfig,
    ) -> Result<Self, String> {
        let flows = storage.load_flows()?;
        let project_groups = storage.load_project_groups()?;
        let mut persisted = storage.load_state()?;
        let now = host.clock.now_unix_secs();
        persisted.dedup.prune(now);

        // Recover any runs that were in flight when Flux crashed or exited abruptly so work is
        // never silently lost to dedup.
        let mut recovered_crash = false;
        if !persisted.in_flight.is_empty() {
            recovered_crash = true;
            let interrupted = std::mem::take(&mut persisted.in_flight);
            for run in interrupted {
                let private = run.event.scope == EventScope::Private
                    || flows.get(&run.flow_id).is_some_and(|flow| flow.private);
                if private {
                    continue;
                }
                persisted.next_seq = persisted.next_seq.saturating_add(1);
                let digest_id = format!("dig-{}", persisted.next_seq);
                push_digest_bounded(
                    &mut persisted.digest,
                    DigestEntry {
                        digest_id,
                        flow_id: run.flow_id,
                        trigger_node_id: run.trigger_node_id,
                        coalesce_key: run.coalesce_key,
                        reason: DigestReason::InterruptedByCrash,
                        added_at_unix: now,
                        coalesced_count: 1,
                        event: run.event,
                    },
                    config.max_digest_entries,
                );
            }
        }

        if let Err(err) = storage.prune_run_log(now) {
            log::warn!("Failed to prune flow run log: {err}");
        }

        let initial_gen = if recovered_crash {
            storage.save_state_if_newer(&persisted, 1)?;
            1
        } else {
            0
        };

        let mut timer_last_fire = HashMap::new();
        for flow in flows.values() {
            if flow.enabled {
                for node in &flow.nodes {
                    if let NodeKind::Trigger(cfg) = &node.kind
                        && cfg.plugin_id == TIMER_PLUGIN_ID
                    {
                        timer_last_fire.insert((flow.id.clone(), node.id.clone()), now);
                    }
                }
            }
        }

        let mut referenced_worktrees: Vec<PathBuf> = Vec::new();
        for item in persisted.paused_queue.items() {
            if let Some(cp) = &item.checkpoint {
                for (_, wt, _) in &cp.active_worktrees {
                    referenced_worktrees.push(wt.clone());
                }
            }
        }
        for appr in &persisted.pending_approvals {
            for (_, wt, _) in &appr.active_worktrees {
                referenced_worktrees.push(wt.clone());
            }
        }
        host.flux_ops.sweep_orphan_worktrees(&referenced_worktrees);

        let engine = Self {
            storage,
            host,
            config,
            state: Mutex::new(EngineState {
                flows,
                project_groups,
                persisted,
                generation: initial_gen,
                io_history: VecDeque::new(),
                reusable_sessions: HashMap::new(),
                timer_last_fire,
                keep_awake_held: false,
            }),
            active_runs: Mutex::new(ActiveRunsState::default()),
            trace_subs: Mutex::new(Vec::new()),
            wake_hook: Mutex::new(None),
        };
        engine.sync_keep_awake();
        Ok(engine)
    }

    fn set_wake_hook(&self, hook: Option<WakeHook>) {
        *self
            .wake_hook
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = hook;
    }

    fn notify_service(&self) {
        let hook = self
            .wake_hook
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone();
        if let Some(wake) = hook {
            wake();
        }
    }

    fn persist_state(&self, snapshot: &PersistedFlowState, generation: u64) -> Result<(), String> {
        self.storage
            .save_state_if_newer(snapshot, generation)
            .map(|_| ())
    }

    fn persist_best_effort(&self, snapshot: &PersistedFlowState, generation: u64, what: &str) {
        if let Err(err) = self.persist_state(snapshot, generation) {
            log::error!("Failed to persist flow state ({what}): {err}");
        }
    }

    /// Subscribes to live [`TraceEvent`] notifications over a `futures` channel.
    pub fn subscribe_trace(&self) -> UnboundedReceiver<TraceEvent> {
        let (tx, rx) = mpsc::unbounded();
        self.trace_subs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .push(tx);
        rx
    }

    fn emit_trace(&self, event: TraceEvent) {
        let mut subs = self
            .trace_subs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        subs.retain(|tx| tx.unbounded_send(event.clone()).is_ok());
    }

    pub fn config(&self) -> &EngineConfig {
        &self.config
    }

    pub fn storage(&self) -> &FlowStorage {
        &self.storage
    }

    /// Lists active trigger subscriptions across all enabled flows (empty when kill switch is on
    /// or no flows are enabled) so plugins only emit events that an active flow consumes.
    pub fn active_trigger_subscriptions(&self) -> Vec<TriggerSubscription> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.persisted.kill_switch {
            return Vec::new();
        }
        let mut out = Vec::new();
        for flow in state.flows.values() {
            if !flow.enabled {
                continue;
            }
            for node in &flow.nodes {
                if let NodeKind::Trigger(cfg) = &node.kind
                    && cfg.plugin_id != TIMER_PLUGIN_ID
                {
                    out.push(TriggerSubscription {
                        plugin_id: cfg.plugin_id.clone(),
                        trigger_id: cfg.trigger_id.clone(),
                        settings: cfg.settings.clone(),
                    });
                }
            }
        }
        out
    }

    /// Returns a consistent snapshot for UI rendering.
    pub fn snapshot(&self) -> EngineSnapshot {
        let active = self
            .active_runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let active_runs = active.runs.len();
        let active_code_runs = active
            .runs
            .values()
            .filter(|r| r.work_kind == WorkKind::Code)
            .count();
        let active_flow_ids: Vec<FlowId> =
            active.runs.values().map(|r| r.flow_id.clone()).collect();
        drop(active);

        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        EngineSnapshot {
            kill_switch: state.persisted.kill_switch,
            keep_awake_held: state.keep_awake_held,
            active_runs,
            active_code_runs,
            active_flow_ids,
            flows: state.flows.values().cloned().collect(),
            project_groups: state.project_groups.clone(),
            pending_approvals: state
                .persisted
                .pending_approvals
                .iter()
                .filter(|p| !p.summary.private)
                .map(|p| p.summary.clone())
                .collect(),
            private_approvals: state
                .persisted
                .pending_approvals
                .iter()
                .filter(|p| p.summary.private)
                .map(|p| p.summary.clone())
                .collect(),
            paused_queue: state.persisted.paused_queue.items().to_vec(),
            digest: state.persisted.digest.clone(),
        }
    }

    /// Returns the in-memory step I/O snapshot for `run_id` (Inspector "Data" tab).
    pub fn run_io(&self, run_id: &RunId) -> Option<RunIoSnapshot> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state
            .io_history
            .iter()
            .rev()
            .find(|snap| &snap.run_id == run_id)
            .cloned()
    }

    /// Reads recent sanitized run entries from `flow-runs.jsonl`.
    /// One entry per run with its latest state ([`latest_run_entries`]), newest last.
    pub fn run_log(&self, max_entries: usize) -> Result<Vec<RunLogEntry>, String> {
        let mut entries = latest_run_entries(self.storage.read_run_log(0)?);
        if max_entries > 0 && entries.len() > max_entries {
            let start = entries.len() - max_entries;
            entries.drain(..start);
        }
        Ok(entries)
    }

    /// Validates, saves to `flows/<id>.json`, and registers `flow`.
    pub fn save_flow(&self, flow: Flow) -> Result<(), String> {
        for node in &flow.nodes {
            if let NodeKind::Trigger(cfg) = &node.kind
                && cfg.plugin_id == TIMER_PLUGIN_ID
            {
                crate::schedule::validate_timer_settings(&cfg.trigger_id, &cfg.settings)
                    .map_err(|err| format!("invalid timer on node '{}': {err}", node.id))?;
            }
        }
        self.storage.save_flow(&flow)?;
        let enabled = flow.enabled;
        let now = self.host.clock.now_unix_secs();
        {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let active_timer_nodes: HashSet<NodeId> = if flow.enabled {
                flow.nodes
                    .iter()
                    .filter_map(|n| match &n.kind {
                        NodeKind::Trigger(cfg) if cfg.plugin_id == TIMER_PLUGIN_ID => {
                            Some(n.id.clone())
                        }
                        _ => None,
                    })
                    .collect()
            } else {
                HashSet::new()
            };
            let fid = flow.id.clone();
            state
                .timer_last_fire
                .retain(|(f, n), _| f != &fid || active_timer_nodes.contains(n));
            for nid in active_timer_nodes {
                state
                    .timer_last_fire
                    .entry((fid.clone(), nid))
                    .or_insert(now);
            }
            state.flows.insert(fid, flow);
        }
        self.sync_keep_awake();
        if enabled {
            self.notify_service();
        }
        Ok(())
    }

    /// Deletes a workflow and clears its queued events, pending approvals, digest entries, and
    /// any temporary worktrees attached to them.
    pub fn delete_flow(&self, flow_id: &FlowId) -> Result<(), String> {
        self.storage.delete_flow(flow_id)?;
        let (snapshot, rev, mut worktrees_to_clean) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.flows.remove(flow_id);
            state.timer_last_fire.retain(|(f, _), _| f != flow_id);
            let mut worktrees = Vec::new();
            for item in state.persisted.paused_queue.remove_flow(flow_id) {
                if let Some(cp) = item.checkpoint {
                    worktrees.extend(cp.active_worktrees);
                }
            }
            let mut kept_approvals = Vec::with_capacity(state.persisted.pending_approvals.len());
            for appr in state.persisted.pending_approvals.drain(..) {
                if &appr.summary.flow_id == flow_id {
                    worktrees.extend(appr.active_worktrees);
                } else {
                    kept_approvals.push(appr);
                }
            }
            state.persisted.pending_approvals = kept_approvals;
            state.persisted.digest.retain(|d| &d.flow_id != flow_id);
            let (snap, rev) = state.snapshot_for_save();
            (snap, rev, worktrees)
        };
        self.persist_state(&snapshot, rev)?;
        self.cleanup_run_worktrees(&mut worktrees_to_clean);
        self.sync_keep_awake();
        Ok(())
    }

    /// Toggles whether `flow_id` is enabled and persists `flows/<id>.json`.
    pub fn set_flow_enabled(&self, flow_id: &FlowId, enabled: bool) -> Result<(), String> {
        let now = self.host.clock.now_unix_secs();
        let updated = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let flow = state
                .flows
                .get_mut(flow_id)
                .ok_or_else(|| format!("flow '{flow_id}' not found"))?;
            flow.enabled = enabled;
            let cloned = flow.clone();
            if enabled {
                for node in &cloned.nodes {
                    if let NodeKind::Trigger(cfg) = &node.kind
                        && cfg.plugin_id == TIMER_PLUGIN_ID
                    {
                        state
                            .timer_last_fire
                            .insert((flow_id.clone(), node.id.clone()), now);
                    }
                }
            } else {
                state.timer_last_fire.retain(|(f, _), _| f != flow_id);
            }
            cloned
        };
        self.storage.save_flow(&updated)?;
        self.sync_keep_awake();
        if enabled {
            self.notify_service();
        }
        Ok(())
    }

    /// Replaces the saved project groups (`project-groups.json`).
    pub fn set_project_groups(&self, groups: Vec<ProjectGroup>) -> Result<(), String> {
        self.storage.save_project_groups(&groups)?;
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.project_groups = groups;
        Ok(())
    }

    /// Resets the consecutive-reply streak for `(flow_id, context_key)` (e.g. when the user
    /// participates in the chat/task manually).
    pub fn reset_streak(&self, flow_id: &FlowId, context_key: &str) {
        let (snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.persisted.guards.reset_streak(flow_id, context_key);
            state.snapshot_for_save()
        };
        self.persist_best_effort(&snapshot, rev, "reset_streak");
    }

    /// Global "Stop all" kill switch. When activated: cancels every active run, closes live
    /// reusable agent processes, stops queue draining, releases keep-awake, and persists the flag
    /// so automations do not resume unexpectedly after a restart. Turning it off wakes `FlowService`
    /// so eligible queued items can resume cleanly.
    pub fn set_kill_switch(&self, active: bool) {
        let now = self.host.clock.now_unix_secs();
        let (changed, snapshot, rev, sessions_to_close) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let changed = state.persisted.kill_switch != active;
            state.persisted.kill_switch = active;
            if !active && changed {
                // Re-seed native timer slots when releasing Stop All so overdue schedules do not
                // stampede simultaneously.
                for last in state.timer_last_fire.values_mut() {
                    *last = now;
                }
            }
            let sessions = if active {
                let mut list = Vec::new();
                for sess in state.reusable_sessions.values_mut() {
                    if sess.live {
                        sess.live = false;
                        list.push((sess.agent_id.clone(), sess.session_id.clone()));
                    }
                }
                list
            } else {
                Vec::new()
            };
            let (snap, rev) = state.snapshot_for_save();
            (changed, snap, rev, sessions)
        };
        self.persist_best_effort(&snapshot, rev, "set_kill_switch");

        if active {
            let to_cancel: Vec<(RunId, Arc<AtomicBool>)> = {
                let active = self
                    .active_runs
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner);
                active
                    .runs
                    .iter()
                    .map(|(id, entry)| (id.clone(), Arc::clone(&entry.cancel)))
                    .collect()
            };
            for (run_id, flag) in to_cancel {
                flag.store(true, Ordering::SeqCst);
                self.host.runner.cancel_run(&run_id);
            }
            for (agent_id, session_id) in sessions_to_close {
                self.host.runner.close_session(&agent_id, &session_id);
            }
        }

        self.sync_keep_awake();
        if !active {
            self.notify_service();
        }
        if changed {
            self.emit_trace(TraceEvent::KillSwitchChanged { active });
            if active {
                self.host.notifier.notify(FlowNotification {
                    kind: NotificationKind::KillSwitch,
                    flow_id: None,
                    title: "All automations stopped".into(),
                    body: "Active runs were cancelled and queue draining is paused.".into(),
                    send_to_remote: true,
                    metadata: BTreeMap::new(),
                });
            }
        }
    }

    /// Earliest unix timestamp when the engine next needs a timed wakeup (enabled queue retry,
    /// staleness expiry into digest, approval expiry, or idle session reaping).
    /// Returns `None` when completely idle (0% CPU).
    pub fn next_wake_at(&self) -> Option<u64> {
        let now = self.host.clock.now_unix_secs();
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut earliest: Option<u64> = None;
        let mut consider = |ts: u64| {
            earliest = Some(match earliest {
                Some(prev) => prev.min(ts),
                None => ts,
            });
        };

        if !state.persisted.kill_switch {
            if let Some(queue_wake) = state
                .persisted
                .paused_queue
                .next_wake_at_for(now, |fid| state.flows.get(fid).is_some_and(|f| f.enabled))
            {
                consider(queue_wake);
            }
            for flow in state.flows.values() {
                if !flow.enabled {
                    continue;
                }
                for node in &flow.nodes {
                    if let NodeKind::Trigger(cfg) = &node.kind
                        && cfg.plugin_id == TIMER_PLUGIN_ID
                    {
                        let last = state
                            .timer_last_fire
                            .get(&(flow.id.clone(), node.id.clone()))
                            .copied()
                            .unwrap_or(now);
                        if let Some(next_ts) = next_timer_fire(
                            &cfg.trigger_id,
                            &cfg.settings,
                            last,
                            self.host.clock.as_ref(),
                        ) {
                            consider(next_ts);
                        }
                    }
                }
            }
        }

        for approval in &state.persisted.pending_approvals {
            if let Some(exp) = approval.summary.expires_at_unix {
                consider(exp.max(now));
            }
        }

        let idle_timeout = self.config.budgets.session_idle_timeout_secs;
        if idle_timeout > 0 {
            for sess in state.reusable_sessions.values() {
                if sess.live {
                    consider(sess.last_used_unix.saturating_add(idle_timeout));
                }
            }
        }

        earliest
    }

    /// Collects and advances all due built-in `flux.timer` triggers (`interval` / `cron`).
    /// Never fires while kill switch is active; advances each due trigger's `timer_last_fire` to
    /// `now` so one due slot produces exactly one run.
    pub fn pop_due_timer_events(&self) -> Vec<(Flow, NodeId, TriggerConfig, TriggerEvent)> {
        let now = self.host.clock.now_unix_secs();
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if state.persisted.kill_switch {
            return Vec::new();
        }
        let mut due = Vec::new();
        let flows_snapshot: Vec<Flow> = state
            .flows
            .values()
            .filter(|f| f.enabled)
            .cloned()
            .collect();
        for flow in flows_snapshot {
            for node in &flow.nodes {
                if let NodeKind::Trigger(cfg) = &node.kind
                    && cfg.plugin_id == TIMER_PLUGIN_ID
                {
                    let key = (flow.id.clone(), node.id.clone());
                    let last = *state.timer_last_fire.entry(key.clone()).or_insert(now);
                    if let Some(next_ts) = next_timer_fire(
                        &cfg.trigger_id,
                        &cfg.settings,
                        last,
                        self.host.clock.as_ref(),
                    ) && next_ts <= now
                    {
                        state.timer_last_fire.insert(key, now);
                        let event = TriggerEvent {
                            event_id: format!(
                                "timer:{}:{}:{now}",
                                flow.id.as_str(),
                                node.id.as_str()
                            ),
                            plugin_id: TIMER_PLUGIN_ID.to_string(),
                            trigger_id: cfg.trigger_id.clone(),
                            created_at_unix: now,
                            source: crate::event::EventSource::System,
                            is_self_echo: false,
                            origin_target: Some(flow.id.0.clone()),
                            label: node.title.clone(),
                            payload: json!({
                                "fired_at": now,
                                "trigger_id": cfg.trigger_id,
                                "schedule": cfg.settings,
                            }),
                            scope: EventScope::Open,
                            attachments: Vec::new(),
                        };
                        due.push((flow.clone(), node.id.clone(), cfg.clone(), event));
                    }
                }
            }
        }
        due
    }

    /// Runs a single due native timer event directly on its originating flow & trigger node.
    pub fn run_timer_event(
        &self,
        flow: Flow,
        trigger_node_id: NodeId,
        trigger_cfg: TriggerConfig,
        event: TriggerEvent,
    ) -> IngestOutcome {
        self.ingest_for_flow(
            flow,
            trigger_node_id,
            trigger_cfg,
            &event,
            false,
            None,
            None,
            false,
            false,
        )
    }

    /// Delivers a [`TriggerEvent`] to every matching enabled workflow synchronously.
    /// Returns `(flow_id, IngestOutcome)` for each matching enabled workflow.
    pub fn ingest_event(&self, event: TriggerEvent) -> Vec<(FlowId, IngestOutcome)> {
        let matches = self.matching_triggers(&event);
        let mut results = Vec::with_capacity(matches.len());
        for (flow, trigger_node_id, trigger_cfg) in matches {
            let flow_id = flow.id.clone();
            let outcome = self.ingest_for_flow(
                flow,
                trigger_node_id,
                trigger_cfg,
                &event,
                false,
                None,
                None,
                false,
                false,
            );
            results.push((flow_id, outcome));
        }
        results
    }

    /// Places a rate-limited trigger event directly into each matching enabled flow's digest so
    /// bursty plugins never flood runs while still surfacing missed items for manual review.
    pub fn digest_rate_limited_event(&self, event: TriggerEvent) {
        let matches = self.matching_triggers(&event);
        if matches.is_empty() {
            return;
        }
        let now = self.host.clock.now_unix_secs();
        let mut added = Vec::new();
        let (snap, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.persisted.kill_switch {
                return;
            }
            for (flow, trigger_node_id, trigger_cfg) in matches {
                // A private run never reaches the digest: the overflow is dropped.
                if (trigger_cfg.filter_self && event.is_self_echo) || is_private_run(&flow, &event)
                {
                    continue;
                }
                let dedup_key = format!("{}\u{0000}{}", flow.id.as_str(), event.event_id);
                if !state.persisted.dedup.record(dedup_key, now) {
                    continue;
                }
                state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
                let digest_id = format!("dig-{}", state.persisted.next_seq);
                let context_key = resolve_context_key(&flow.id, &trigger_cfg, &event);
                let entry = DigestEntry {
                    digest_id: digest_id.clone(),
                    flow_id: flow.id.clone(),
                    trigger_node_id,
                    coalesce_key: context_key,
                    reason: DigestReason::QueueOverflow,
                    added_at_unix: now,
                    coalesced_count: 1,
                    event: event.clone(),
                };
                push_digest_bounded(
                    &mut state.persisted.digest,
                    entry.clone(),
                    self.config.max_digest_entries,
                );
                added.push(entry);
            }
            if added.is_empty() {
                return;
            }
            state.snapshot_for_save()
        };
        self.persist_best_effort(&snap, rev, "rate_limited_digest");
        for entry in added {
            self.emit_trace(TraceEvent::DigestEntryAdded {
                digest_id: entry.digest_id.clone(),
                flow_id: entry.flow_id.clone(),
                event_id: entry.event.event_id.clone(),
                label: entry.event.label.clone(),
                reason: DigestReason::QueueOverflow,
            });
            self.host.notifier.notify(FlowNotification {
                kind: NotificationKind::DigestReady,
                flow_id: Some(entry.flow_id),
                title: "Event rate limit reached".into(),
                body: safe_summary(&format!(
                    "Rate-limited event '{}' was moved to the digest.",
                    entry.event.label
                )),
                send_to_remote: true,
                metadata: BTreeMap::from([
                    ("label".into(), entry.event.label),
                    ("digest_id".into(), entry.digest_id),
                ]),
            });
        }
    }

    /// Runs a Dry-Run ("Тестовый прогон") with default options on `flow_id`.
    pub fn dry_run(&self, flow_id: &FlowId, event: TriggerEvent) -> Result<DryRunReport, String> {
        self.dry_run_with_options(flow_id, event, DryRunOptions::default())
    }

    /// Runs a Dry-Run ("Тестовый прогон") on `flow_id` with a real or synthetic `event` and
    /// explicit simulation options. Works even while the kill switch is active, never calls
    /// external write tools, never mutates dedup/guards/queue/digest, and never appends to
    /// `flow-runs.jsonl`. Emits live `TraceEvent`s with `dry_run: true`.
    pub fn dry_run_with_options(
        &self,
        flow_id: &FlowId,
        event: TriggerEvent,
        options: DryRunOptions,
    ) -> Result<DryRunReport, String> {
        let (flow, project_groups, run_id) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let flow = state
                .flows
                .get(flow_id)
                .cloned()
                .ok_or_else(|| format!("flow '{flow_id}' not found"))?;
            let groups = state.project_groups.clone();
            state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
            let run_id = RunId::new(format!("dry-{}", state.persisted.next_seq));
            (flow, groups, run_id)
        };

        let (trigger_node_id, trigger_cfg) = flow
            .nodes
            .iter()
            .find_map(|n| match &n.kind {
                NodeKind::Trigger(cfg)
                    if cfg.plugin_id == event.plugin_id && cfg.trigger_id == event.trigger_id =>
                {
                    Some((n.id.clone(), cfg.clone()))
                }
                _ => None,
            })
            .or_else(|| {
                flow.nodes.iter().find_map(|n| match &n.kind {
                    NodeKind::Trigger(cfg) => Some((n.id.clone(), cfg.clone())),
                    _ => None,
                })
            })
            .ok_or_else(|| format!("flow '{flow_id}' has no trigger node"))?;

        let now = self.host.clock.now_unix_secs();
        let would_be_filtered_self_echo = trigger_cfg.filter_self && event.is_self_echo;
        let would_be_stale_digest = is_stale_on_arrival(&trigger_cfg, &event, now);
        let context_key = resolve_context_key(flow_id, &trigger_cfg, &event);
        let resolved_project =
            resolve_flow_project(&flow.scope, &project_groups, &event.payload, None);
        let autonomy_valid = flow.is_full_autonomy_valid();
        let private = is_private_run(&flow, &event);

        let mut ctx = RunExecution {
            run_id: run_id.clone(),
            flow,
            project_groups,
            event: event.clone(),
            trigger_node_id: trigger_node_id.clone(),
            trigger_cfg,
            context_key,
            work_kind: WorkKind::Chat,
            selected_agent: None,
            selected_agent_reserve_5h: None,
            resolved_project,
            active_worktrees: Vec::new(),
            security: RunSecurityContext::from_event(
                event.source,
                Some(event.plugin_id.clone()),
                event.origin_target.clone(),
                autonomy_valid,
            ),
            variables: initial_variables(&event),
            started_at_unix: now,
            path: Vec::new(),
            edges: Vec::new(),
            step_durations_ms: Vec::new(),
            steps_io: Vec::new(),
            simulated_approvals: Vec::new(),
            pause_reason: None,
            paused_at_nodes: Vec::new(),
            did_send_action: false,
            has_prior_steps: false,
            is_drained: false,
            forced: false,
            pause_notified: false,
            dry_run: true,
            dry_run_options: options,
            cancel: Arc::new(AtomicBool::new(false)),
            private,
            touched_private_target: false,
        };

        self.emit_trace(TraceEvent::RunStarted {
            run_id: run_id.clone(),
            flow_id: flow_id.clone(),
            event_id: event.event_id.clone(),
            dry_run: true,
            at_unix: now,
        });

        let (status, summary) = self.execute_from(&mut ctx, vec![trigger_node_id]);

        let summary = if ctx.private {
            private_summary(&ctx.event.label)
        } else {
            summary
        };
        if ctx.private {
            mask_private_steps(&mut ctx.steps_io);
        }
        self.emit_trace(TraceEvent::RunFinished {
            run_id: run_id.clone(),
            flow_id: flow_id.clone(),
            status: status.clone(),
            summary: summary.clone(),
            dry_run: true,
        });

        self.record_io_snapshot(RunIoSnapshot {
            run_id: run_id.clone(),
            flow_id: flow_id.clone(),
            dry_run: true,
            steps: ctx.steps_io.clone(),
            private: ctx.private,
        });

        Ok(DryRunReport {
            run_id,
            flow_id: flow_id.clone(),
            status,
            selected_agent: ctx.selected_agent.map(|id| id.as_str().to_string()),
            visited_nodes: ctx.path,
            traversed_edges: ctx.edges,
            steps: ctx.steps_io,
            simulated_approvals: ctx.simulated_approvals,
            pause_reason: ctx.pause_reason,
            summary,
            tainted_by_foreign_text: ctx.security.tainted_by_foreign_text,
            would_be_filtered_self_echo,
            would_be_stale_digest,
        })
    }

    /// Resolves a pending approval card (even after a Flux restart) and resumes the paused graph.
    /// Guarantees at-most-once execution by persisting approval removal BEFORE calling external
    /// tools, respects concurrency limits, and re-queues if a downstream node pauses.
    pub fn resolve_approval(
        &self,
        approval_id: &str,
        resolution: ApprovalResolution,
    ) -> Result<RunStatus, String> {
        let now = self.host.clock.now_unix_secs();

        // Validate approval existence, edit permission, and expiry BEFORE mutating state.
        let (mut pending, flow, project_groups, kill_switch, snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let pos = state
                .persisted
                .pending_approvals
                .iter()
                .position(|p| p.summary.approval_id == approval_id)
                .ok_or_else(|| format!("approval '{approval_id}' not found"))?;
            let preview = &state.persisted.pending_approvals[pos];
            if matches!(resolution, ApprovalResolution::ApproveEdited { .. })
                && !preview.summary.allow_edit
            {
                return Err(format!(
                    "editing is not allowed for approval '{approval_id}'"
                ));
            }
            if preview
                .summary
                .expires_at_unix
                .is_some_and(|exp| now >= exp)
                && !matches!(resolution, ApprovalResolution::Reject)
            {
                return Err(format!("approval '{approval_id}' has expired"));
            }

            let pending = state.persisted.pending_approvals.remove(pos);
            let flow = state.flows.get(&pending.summary.flow_id).cloned();
            let groups = state.project_groups.clone();
            let kill = state.persisted.kill_switch;
            let (snap, rev) = state.snapshot_for_save();
            (pending, flow, groups, kill, snap, rev)
        };

        // At-most-once guarantee: persist removal BEFORE calling any external tool. If persistence
        // fails, restore the pending approval in memory and return Err.
        if let Err(err) = self.persist_state(&snapshot, rev) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.persisted.pending_approvals.push(pending);
            return Err(format!(
                "refusing to execute approval '{approval_id}' because state save failed: {err}"
            ));
        }

        let approved = !matches!(resolution, ApprovalResolution::Reject);
        self.emit_trace(TraceEvent::ApprovalResolved {
            approval_id: approval_id.to_string(),
            run_id: pending.summary.run_id.clone(),
            flow_id: pending.summary.flow_id.clone(),
            approved,
        });

        if kill_switch {
            let summary = "Cancelled while kill switch was active".to_string();
            self.cleanup_run_worktrees(&mut pending.active_worktrees);
            self.finish_persisted_run(&pending, RunStatus::Cancelled, summary);
            return Ok(RunStatus::Cancelled);
        }

        let Some(flow) = flow else {
            let summary = "Flow was deleted before approval was resolved".to_string();
            self.cleanup_run_worktrees(&mut pending.active_worktrees);
            self.finish_persisted_run(&pending, RunStatus::Cancelled, summary);
            return Ok(RunStatus::Cancelled);
        };

        let trigger_node_id = pending
            .path
            .first()
            .cloned()
            .unwrap_or_else(|| pending.summary.node_id.clone());
        let trigger_cfg = flow
            .node(&trigger_node_id)
            .and_then(|n| match &n.kind {
                NodeKind::Trigger(cfg) => Some(cfg.clone()),
                _ => None,
            })
            .unwrap_or_else(fallback_trigger_config);

        let synthetic_event = TriggerEvent {
            event_id: pending.event_id.clone(),
            plugin_id: trigger_cfg.plugin_id.clone(),
            trigger_id: trigger_cfg.trigger_id.clone(),
            created_at_unix: pending.started_at_unix,
            source: if pending.security.tainted_by_foreign_text {
                crate::event::EventSource::OtherPerson
            } else {
                crate::event::EventSource::Author
            },
            is_self_echo: false,
            origin_target: pending.security.origin_target.clone(),
            label: pending.event_label.clone(),
            payload: pending
                .variables
                .get("trigger")
                .cloned()
                .unwrap_or(Value::Null),
            scope: if pending.summary.private {
                EventScope::Private
            } else {
                EventScope::Open
            },
            attachments: Vec::new(),
        };
        let resolved_project =
            resolve_flow_project(&flow.scope, &project_groups, &synthetic_event.payload, None);

        // Re-sync live autonomy validity from the current saved flow (revoking autonomy affects
        // already-waiting approvals immediately).
        let mut security = pending.security.clone();
        security.flow_full_autonomy_confirmed = flow.is_full_autonomy_valid();

        let cancel = Arc::new(AtomicBool::new(false));
        let mut ctx = RunExecution {
            run_id: pending.summary.run_id.clone(),
            flow: flow.clone(),
            project_groups,
            event: synthetic_event,
            trigger_node_id: trigger_node_id.clone(),
            trigger_cfg: trigger_cfg.clone(),
            context_key: pending.context_key.clone(),
            work_kind: pending.work_kind,
            selected_agent: pending.selected_agent.clone().map(AgentId::new),
            selected_agent_reserve_5h: None,
            resolved_project: pending.resolved_project.clone().or(resolved_project),
            active_worktrees: pending.active_worktrees.clone(),
            security,
            variables: pending.variables.clone(),
            started_at_unix: pending.started_at_unix,
            path: pending.path.clone(),
            edges: pending.edges.clone(),
            step_durations_ms: pending.step_durations_ms.clone(),
            steps_io: Vec::new(),
            simulated_approvals: Vec::new(),
            pause_reason: None,
            paused_at_nodes: Vec::new(),
            did_send_action: false,
            has_prior_steps: true,
            is_drained: false,
            forced: false,
            pause_notified: false,
            dry_run: false,
            dry_run_options: DryRunOptions::default(),
            cancel: Arc::clone(&cancel),
            private: pending.summary.private || flow.private,
            touched_private_target: pending.touched_private_target,
        };

        // Respect concurrency cap & per-context exclusion even on approval resumption.
        if let Err(admit_err) = self.try_admit_run(
            ctx.run_id.clone(),
            flow.id.clone(),
            ctx.context_key.clone(),
            ctx.work_kind,
            Arc::clone(&cancel),
            false,
        ) {
            let reason = match admit_err {
                AdmitError::ConcurrencyLimit(wk) => PauseReason::ConcurrencyLimit { work_kind: wk },
                AdmitError::ContextBusy => PauseReason::ContextBusy,
            };
            // Prepare checkpoint so the approved work runs as soon as a slot frees!
            match &pending.resume_point {
                ApprovalResumePoint::ApprovalNode { node_id } => {
                    let next_nodes = match resolution {
                        ApprovalResolution::Approve | ApprovalResolution::ApproveEdited { .. } => {
                            let effective_text = match resolution {
                                ApprovalResolution::ApproveEdited { edited_text } => edited_text,
                                _ => pending.summary.draft_text.clone(),
                            };
                            ctx.security.human_approved_draft = Some(ApprovedDraftGrant {
                                approval_id: pending.summary.approval_id.clone(),
                                target: pending.summary.target.clone(),
                                text: effective_text.clone(),
                            });
                            set_approved_vars(
                                &mut ctx.variables,
                                &effective_text,
                                &pending.summary.target,
                            );
                            let mut next = self.follow_edges(&mut ctx, node_id, "approved");
                            next.extend(pending.pending_nodes.clone());
                            next
                        }
                        ApprovalResolution::Reject => {
                            set_rejected_vars(&mut ctx.variables);
                            let mut next = self.follow_edges(&mut ctx, node_id, "rejected");
                            next.extend(pending.pending_nodes.clone());
                            next
                        }
                    };
                    if next_nodes.is_empty() {
                        let status = if approved {
                            RunStatus::Completed
                        } else {
                            RunStatus::Rejected
                        };
                        self.cleanup_run_worktrees(&mut ctx.active_worktrees);
                        self.finalize_real_run(
                            &ctx,
                            status.clone(),
                            format!("Resolved approval ({})", ctx.event.label),
                        );
                        return Ok(status);
                    }
                    ctx.paused_at_nodes = next_nodes;
                    let cp = ctx.to_checkpoint();
                    self.enqueue_checkpoint(&ctx, cp, PausePolicy::QueueAndRun, reason, false);
                    return Ok(RunStatus::Paused);
                }
                ApprovalResumePoint::PluginActionNode {
                    node_id,
                    draft_field,
                    rendered_arguments,
                    ..
                } => {
                    if !approved {
                        self.cleanup_run_worktrees(&mut ctx.active_worktrees);
                        self.finalize_real_run(
                            &ctx,
                            RunStatus::Rejected,
                            format!("Action rejected ({})", ctx.event.label),
                        );
                        return Ok(RunStatus::Rejected);
                    }
                    let effective_text = match resolution {
                        ApprovalResolution::ApproveEdited { edited_text } => edited_text,
                        _ => draft_field
                            .as_deref()
                            .and_then(|f| rendered_arguments.get(f))
                            .and_then(Value::as_str)
                            .unwrap_or(&pending.summary.draft_text)
                            .to_string(),
                    };
                    ctx.security.human_approved_draft = Some(ApprovedDraftGrant {
                        approval_id: pending.summary.approval_id.clone(),
                        target: pending.summary.target.clone(),
                        text: effective_text.clone(),
                    });
                    set_approved_vars(&mut ctx.variables, &effective_text, &pending.summary.target);
                    let mut next = vec![node_id.clone()];
                    next.extend(pending.pending_nodes.clone());
                    ctx.paused_at_nodes = next;
                    let cp = ctx.to_checkpoint();
                    self.enqueue_checkpoint(&ctx, cp, PausePolicy::QueueAndRun, reason, false);
                    return Ok(RunStatus::Paused);
                }
            }
        }

        let (status, summary) = match pending.resume_point {
            ApprovalResumePoint::ApprovalNode { node_id } => match resolution {
                ApprovalResolution::Approve | ApprovalResolution::ApproveEdited { .. } => {
                    let effective_text = match resolution {
                        ApprovalResolution::ApproveEdited { edited_text } => edited_text,
                        _ => pending.summary.draft_text.clone(),
                    };
                    ctx.security.human_approved_draft = Some(ApprovedDraftGrant {
                        approval_id: pending.summary.approval_id.clone(),
                        target: pending.summary.target.clone(),
                        text: effective_text.clone(),
                    });
                    set_approved_vars(&mut ctx.variables, &effective_text, &pending.summary.target);
                    let mut next = self.follow_edges(&mut ctx, &node_id, "approved");
                    next.extend(pending.pending_nodes);
                    if next.is_empty() {
                        (
                            RunStatus::Completed,
                            format!("Approved ({})", ctx.event.label),
                        )
                    } else {
                        self.execute_from(&mut ctx, next)
                    }
                }
                ApprovalResolution::Reject => {
                    set_rejected_vars(&mut ctx.variables);
                    let mut next = self.follow_edges(&mut ctx, &node_id, "rejected");
                    next.extend(pending.pending_nodes);
                    if next.is_empty() {
                        (
                            RunStatus::Rejected,
                            format!("Rejected ({})", ctx.event.label),
                        )
                    } else {
                        self.execute_from(&mut ctx, next)
                    }
                }
            },
            ApprovalResumePoint::PluginActionNode {
                node_id,
                plugin_id,
                tool_name,
                mut rendered_arguments,
                draft_field,
                output_port,
            } => match resolution {
                ApprovalResolution::Approve | ApprovalResolution::ApproveEdited { .. } => {
                    if let ApprovalResolution::ApproveEdited { edited_text } = resolution
                        && let Some(field) = draft_field
                        && let Some(obj) = rendered_arguments.as_object_mut()
                    {
                        obj.insert(field, Value::String(edited_text));
                    }
                    let started = Instant::now();
                    let outcome = self.host.tools.call_tool(PluginToolRequest {
                        run_id: ctx.run_id.clone(),
                        flow_id: ctx.flow.id.clone(),
                        node_id: node_id.clone(),
                        plugin_id: plugin_id.clone(),
                        tool_name: tool_name.clone(),
                        arguments: rendered_arguments.clone(),
                        auto_confirm: true,
                        cancel: Arc::clone(&ctx.cancel),
                    });
                    let dur_ms = started.elapsed().as_millis() as u64;
                    ctx.step_durations_ms.push((node_id.clone(), dur_ms));
                    match outcome {
                        PluginToolOutcome::Completed {
                            output,
                            summary,
                            contains_foreign_text,
                        } => {
                            if contains_foreign_text {
                                ctx.security.mark_tainted();
                            }
                            ctx.did_send_action = true;
                            let step_out = json!({
                                "plugin_id": plugin_id,
                                "tool_name": tool_name,
                                "output": output,
                                "summary": summary,
                            });
                            set_node_output(&mut ctx.variables, &node_id, step_out.clone());
                            ctx.steps_io.push(StepIoRecord {
                                node_id: node_id.clone(),
                                input: rendered_arguments,
                                output: step_out,
                                duration_ms: dur_ms,
                                port_taken: Some(output_port.clone()),
                                error: None,
                            });
                            self.emit_trace(TraceEvent::NodeFinished {
                                run_id: ctx.run_id.clone(),
                                flow_id: ctx.flow.id.clone(),
                                node_id: node_id.clone(),
                                duration_ms: dur_ms,
                                port: Some(output_port.clone()),
                                dry_run: false,
                            });
                            let mut next = self.follow_edges(&mut ctx, &node_id, &output_port);
                            next.extend(pending.pending_nodes);
                            if next.is_empty() {
                                (
                                    RunStatus::Completed,
                                    format!("Completed after approval ({})", ctx.event.label),
                                )
                            } else {
                                self.execute_from(&mut ctx, next)
                            }
                        }
                        PluginToolOutcome::Error(err) => {
                            ctx.steps_io.push(StepIoRecord {
                                node_id: node_id.clone(),
                                input: rendered_arguments,
                                output: Value::Null,
                                duration_ms: dur_ms,
                                port_taken: None,
                                error: Some(err),
                            });
                            (
                                RunStatus::Failed,
                                format!("Plugin action '{}' failed (tool error)", tool_name),
                            )
                        }
                    }
                }
                ApprovalResolution::Reject => (
                    RunStatus::Rejected,
                    format!("Action rejected ({})", ctx.event.label),
                ),
            },
        };

        self.unregister_active_run(&ctx.run_id);

        if !matches!(status, RunStatus::WaitingApproval | RunStatus::Paused) {
            self.cleanup_run_worktrees(&mut ctx.active_worktrees);
        }

        if status == RunStatus::WaitingApproval {
            // A downstream approval node saved its own checkpoint; do not finalize as finished.
            self.record_io_snapshot(RunIoSnapshot {
                run_id: ctx.run_id.clone(),
                flow_id: ctx.flow.id.clone(),
                dry_run: false,
                steps: ctx.steps_io.clone(),
                private: ctx.private,
            });
            return Ok(RunStatus::WaitingApproval);
        }

        if status == RunStatus::Paused
            && let Some(reason) = ctx.pause_reason.clone()
        {
            let cp = ctx.to_checkpoint();
            self.enqueue_checkpoint(&ctx, cp, PausePolicy::QueueAndRun, reason, true);
            self.finalize_real_run(&ctx, RunStatus::Paused, summary);
            return Ok(RunStatus::Paused);
        }

        self.finalize_real_run(&ctx, status.clone(), summary);
        Ok(status)
    }

    /// Manually triggers processing of a single digest entry ("Разобрать" button in Pulse/bot).
    /// Validates the flow and trigger BEFORE removing the entry so an error never loses the item.
    pub fn process_digest_entry(&self, digest_id: &str) -> Result<IngestOutcome, String> {
        let (entry, flow, trigger_cfg, snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let pos = state
                .persisted
                .digest
                .iter()
                .position(|d| d.digest_id == digest_id)
                .ok_or_else(|| format!("digest entry '{digest_id}' not found"))?;
            let preview = &state.persisted.digest[pos];
            let flow = state
                .flows
                .get(&preview.flow_id)
                .cloned()
                .ok_or_else(|| format!("flow '{}' not found", preview.flow_id))?;
            let trigger_cfg = flow
                .node(&preview.trigger_node_id)
                .and_then(|n| match &n.kind {
                    NodeKind::Trigger(cfg) => Some(cfg.clone()),
                    _ => None,
                })
                .ok_or_else(|| format!("trigger node '{}' not found", preview.trigger_node_id))?;
            let entry = state.persisted.digest.remove(pos);
            let (snap, rev) = state.snapshot_for_save();
            (entry, flow, trigger_cfg, snap, rev)
        };
        if let Err(err) = self.persist_state(&snapshot, rev) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.persisted.digest.push(entry);
            return Err(format!("failed to persist digest removal: {err}"));
        }

        Ok(self.ingest_for_flow(
            flow,
            entry.trigger_node_id,
            trigger_cfg,
            &entry.event,
            true,
            None,
            None,
            false,
            false,
        ))
    }

    /// Runs a paused-queue item at once, by the user's hand («Выполнить сейчас» in Pulse): the soft
    /// limits that paused it don't hold this run (see `RunExecution::forced`). The item leaves the
    /// queue first; a run stopped again by a hard limit (the country check, an exhausted quota)
    /// goes back to it.
    pub fn run_queued_now(
        &self,
        flow_id: &FlowId,
        coalesce_key: &str,
    ) -> Result<IngestOutcome, String> {
        let (item, flow, snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.persisted.kill_switch {
                return Err("kill switch is active".to_string());
            }
            let flow = state
                .flows
                .get(flow_id)
                .cloned()
                .ok_or_else(|| format!("flow '{flow_id}' not found"))?;
            let item = state
                .persisted
                .paused_queue
                .pop_first_matching(|q| &q.flow_id == flow_id && q.coalesce_key == coalesce_key)
                .ok_or_else(|| format!("queued item '{coalesce_key}' not found"))?;
            let (snap, rev) = state.snapshot_for_save();
            (item, flow, snap, rev)
        };
        self.persist_best_effort(&snapshot, rev, "run_queued_now");
        self.sync_keep_awake();
        let trigger_cfg = flow
            .node(&item.trigger_node_id)
            .and_then(|n| match &n.kind {
                NodeKind::Trigger(cfg) => Some(cfg.clone()),
                _ => None,
            })
            .unwrap_or_else(fallback_trigger_config);
        Ok(self.ingest_for_flow(
            flow,
            item.trigger_node_id,
            trigger_cfg,
            &item.latest_event,
            true,
            item.checkpoint,
            Some(item.coalesced_count),
            item.pause_notified,
            true,
        ))
    }

    /// Dismisses a digest entry without running it.
    pub fn dismiss_digest_entry(&self, digest_id: &str) -> bool {
        let (removed, snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let before = state.persisted.digest.len();
            state.persisted.digest.retain(|d| d.digest_id != digest_id);
            let removed = state.persisted.digest.len() != before;
            let (snap, rev) = if removed {
                state.snapshot_for_save()
            } else {
                (PersistedFlowState::default(), 0)
            };
            (removed, snap, rev)
        };
        if removed {
            self.persist_best_effort(&snapshot, rev, "dismiss_digest_entry");
        }
        removed
    }

    /// Periodic / event-driven maintenance: reaps idle sessions, sweeps expired approvals and
    /// stale chat queue items into the digest, and drains eligible queued items without bursting
    /// (stopping at concurrency or quota reserve).
    ///
    /// **Headless / test-only synchronous entry point**: runs drained items on the caller's thread.
    /// `flux-app` MUST NOT call this on the GPUI main thread — call [`FlowService::wake`] instead.
    pub fn tick(&self) -> usize {
        self.reap_idle_sessions();
        self.sweep_expired_approvals();
        self.sweep_expired_queue();
        self.drain_paused_queue()
    }

    /// Closes reusable live agent processes that have seen no events for `session_idle_timeout_secs`.
    pub fn reap_idle_sessions(&self) -> usize {
        let timeout = self.config.budgets.session_idle_timeout_secs;
        if timeout == 0 {
            return 0;
        }
        let now = self.host.clock.now_unix_secs();
        let to_close: Vec<(AgentId, String)> = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let mut list = Vec::new();
            let mut to_remove = Vec::new();
            for (key, sess) in state.reusable_sessions.iter_mut() {
                if sess.live && now.saturating_sub(sess.last_used_unix) >= timeout {
                    sess.live = false;
                    list.push((sess.agent_id.clone(), sess.session_id.clone()));
                    if !sess.resumable {
                        to_remove.push(key.clone());
                    }
                }
            }
            for key in to_remove {
                state.reusable_sessions.remove(&key);
            }
            list
        };
        let count = to_close.len();
        for (agent_id, session_id) in to_close {
            self.host.runner.close_session(&agent_id, &session_id);
        }
        count
    }

    /// Moves expired pending approval cards into the digest so stale drafts are never sent days later.
    pub fn sweep_expired_approvals(&self) -> usize {
        let now = self.host.clock.now_unix_secs();
        let mut private_expired: Vec<PendingApproval> = Vec::new();
        let (expired_entries, expired_worktrees, snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let mut expired = Vec::new();
            let mut kept = Vec::with_capacity(state.persisted.pending_approvals.len());
            for item in state.persisted.pending_approvals.drain(..) {
                if item.summary.expires_at_unix.is_some_and(|exp| now >= exp) {
                    expired.push(item);
                } else {
                    kept.push(item);
                }
            }
            state.persisted.pending_approvals = kept;
            if expired.is_empty() {
                return 0;
            }
            let mut added = Vec::with_capacity(expired.len());
            let mut worktrees = Vec::new();
            for mut pending in expired {
                // A private approval never reaches the digest: its run ends as cancelled.
                if pending.summary.private {
                    worktrees.append(&mut pending.active_worktrees);
                    private_expired.push(pending);
                    continue;
                }
                worktrees.extend(pending.active_worktrees);
                state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
                let digest_id = format!("dig-{}", state.persisted.next_seq);
                let trigger_node_id = pending
                    .path
                    .first()
                    .cloned()
                    .unwrap_or_else(|| pending.summary.node_id.clone());
                let entry = DigestEntry {
                    digest_id,
                    flow_id: pending.summary.flow_id.clone(),
                    trigger_node_id,
                    coalesce_key: pending.context_key.clone(),
                    reason: DigestReason::ApprovalExpired,
                    added_at_unix: now,
                    coalesced_count: 1,
                    event: TriggerEvent {
                        event_id: pending.event_id.clone(),
                        plugin_id: String::new(),
                        trigger_id: String::new(),
                        created_at_unix: pending.started_at_unix,
                        source: if pending.security.tainted_by_foreign_text {
                            crate::event::EventSource::OtherPerson
                        } else {
                            crate::event::EventSource::Author
                        },
                        is_self_echo: false,
                        origin_target: pending.security.origin_target.clone(),
                        label: pending.event_label.clone(),
                        payload: pending
                            .variables
                            .get("trigger")
                            .cloned()
                            .unwrap_or(Value::Null),
                        scope: EventScope::Open,
                        attachments: Vec::new(),
                    },
                };
                added.push(entry.clone());
                push_digest_bounded(
                    &mut state.persisted.digest,
                    entry,
                    self.config.max_digest_entries,
                );
            }
            let (snap, rev) = state.snapshot_for_save();
            (added, worktrees, snap, rev)
        };

        let mut expired_worktrees = expired_worktrees;
        self.cleanup_run_worktrees(&mut expired_worktrees);
        self.persist_best_effort(&snapshot, rev, "sweep_expired_approvals");
        let count = expired_entries.len() + private_expired.len();
        for pending in private_expired {
            self.finish_persisted_run(&pending, RunStatus::Cancelled, String::new());
        }
        for entry in expired_entries {
            self.emit_trace(TraceEvent::DigestEntryAdded {
                digest_id: entry.digest_id,
                flow_id: entry.flow_id,
                event_id: entry.event.event_id,
                label: entry.event.label,
                reason: DigestReason::ApprovalExpired,
            });
        }
        count
    }

    /// Sweeps `WaitUntilStaleThenDigest` queue items whose latest event expired into the digest.
    pub fn sweep_expired_queue(&self) -> usize {
        let now = self.host.clock.now_unix_secs();
        let (added_entries, expired_worktrees, snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let expired = state.persisted.paused_queue.sweep_expired(now);
            if expired.is_empty() {
                return 0;
            }
            let mut added = Vec::with_capacity(expired.len());
            let mut worktrees = Vec::new();
            for item in expired {
                if let Some(cp) = item.checkpoint {
                    worktrees.extend(cp.active_worktrees);
                }
                // A private run's stale event is dropped, never digested.
                let private = item.latest_event.scope == EventScope::Private
                    || state.flows.get(&item.flow_id).is_some_and(|f| f.private);
                if private {
                    continue;
                }
                state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
                let digest_id = format!("dig-{}", state.persisted.next_seq);
                let entry = DigestEntry {
                    digest_id,
                    flow_id: item.flow_id,
                    trigger_node_id: item.trigger_node_id,
                    coalesce_key: item.coalesce_key,
                    reason: DigestReason::ExpiredWhilePaused,
                    added_at_unix: now,
                    coalesced_count: item.coalesced_count,
                    event: item.latest_event,
                };
                added.push(entry.clone());
                push_digest_bounded(
                    &mut state.persisted.digest,
                    entry,
                    self.config.max_digest_entries,
                );
            }
            let (snap, rev) = state.snapshot_for_save();
            (added, worktrees, snap, rev)
        };

        let mut expired_worktrees = expired_worktrees;
        self.cleanup_run_worktrees(&mut expired_worktrees);
        self.persist_best_effort(&snapshot, rev, "sweep_expired_queue");
        self.sync_keep_awake();
        let count = added_entries.len();
        for entry in added_entries {
            self.emit_trace(TraceEvent::DigestEntryAdded {
                digest_id: entry.digest_id.clone(),
                flow_id: entry.flow_id.clone(),
                event_id: entry.event.event_id.clone(),
                label: entry.event.label.clone(),
                reason: DigestReason::ExpiredWhilePaused,
            });
            self.host.notifier.notify(FlowNotification {
                kind: NotificationKind::DigestReady,
                flow_id: Some(entry.flow_id),
                title: "Skipped while paused".into(),
                body: safe_summary(&format!(
                    "Event '{}' expired during pause and was moved to the digest.",
                    entry.event.label
                )),
                send_to_remote: true,
                metadata: BTreeMap::from([
                    ("label".into(), entry.event.label),
                    ("digest_id".into(), entry.digest_id),
                ]),
            });
        }
        count
    }

    /// Pops at most one eligible queued item (fast, non-blocking) so [`FlowService`] can run it on
    /// a worker thread without ever blocking its coordinator thread.
    pub(crate) fn pop_next_drainable(&self) -> Option<(QueuedEvent, Flow, TriggerConfig)> {
        let mut skipped_keys: HashSet<(FlowId, String)> = HashSet::new();

        loop {
            let candidate = {
                let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                if state.persisted.kill_switch {
                    return None;
                }
                state
                    .persisted
                    .paused_queue
                    .items()
                    .iter()
                    .find(|item| {
                        !skipped_keys.contains(&(item.flow_id.clone(), item.coalesce_key.clone()))
                            && state.flows.get(&item.flow_id).is_some_and(|f| f.enabled)
                    })
                    .cloned()
            }?;

            match self.check_still_paused(&candidate) {
                PauseCheck::Ready => {}
                PauseCheck::StillPaused {
                    new_retry_after,
                    new_reason,
                } => {
                    // Advance retry_after strictly into the future if it was in the past (prevents
                    // 100% CPU spin on DST shifts or stale quota windows).
                    let now = self.host.clock.now_unix_secs();
                    let should_update = candidate.retry_after_unix.is_some_and(|ts| ts <= now)
                        || new_retry_after != candidate.retry_after_unix;
                    if should_update {
                        let safe_retry = match new_retry_after {
                            Some(ts) if ts > now => Some(ts),
                            Some(_) => Some(now.saturating_add(STALE_RETRY_BACKOFF_SECS)),
                            None => None,
                        };
                        let (snap, rev) = {
                            let mut state =
                                self.state.lock().unwrap_or_else(PoisonError::into_inner);
                            state.persisted.paused_queue.postpone(
                                &candidate.flow_id,
                                &candidate.coalesce_key,
                                safe_retry,
                                new_reason,
                            );
                            state.snapshot_for_save()
                        };
                        self.persist_best_effort(&snap, rev, "postpone_paused_item");
                    }
                    skipped_keys.insert((candidate.flow_id, candidate.coalesce_key));
                    continue;
                }
            }

            let (popped, flow, snapshot, rev) = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                if state.persisted.kill_switch {
                    return None;
                }
                let popped = state.persisted.paused_queue.pop_first_matching(|q| {
                    q.flow_id == candidate.flow_id && q.coalesce_key == candidate.coalesce_key
                });
                let flow = state.flows.get(&candidate.flow_id).cloned();
                let (snap, rev) = state.snapshot_for_save();
                (popped, flow, snap, rev)
            };
            self.persist_best_effort(&snapshot, rev, "pop_drainable");
            self.sync_keep_awake();

            let (Some(item), Some(flow)) = (popped, flow) else {
                continue;
            };
            let trigger_cfg = flow
                .node(&item.trigger_node_id)
                .and_then(|n| match &n.kind {
                    NodeKind::Trigger(cfg) => Some(cfg.clone()),
                    _ => None,
                })
                .unwrap_or_else(fallback_trigger_config);
            return Some((item, flow, trigger_cfg));
        }
    }

    pub(crate) fn run_drained_item(
        &self,
        item: QueuedEvent,
        flow: Flow,
        trigger_cfg: TriggerConfig,
    ) -> IngestOutcome {
        self.ingest_for_flow(
            flow,
            item.trigger_node_id,
            trigger_cfg,
            &item.latest_event,
            true,
            item.checkpoint,
            Some(item.coalesced_count),
            item.pause_notified,
            false,
        )
    }

    /// Drains queued events in FIFO order synchronously without bursting: stops immediately if
    /// kill switch is active, concurrency cap is reached, or quota/region/resources still block.
    pub fn drain_paused_queue(&self) -> usize {
        let mut launched = 0usize;
        let max_attempts = self.config.max_queue_per_flow.saturating_mul(8).max(32);

        for _ in 0..max_attempts {
            let Some((item, flow, trigger_cfg)) = self.pop_next_drainable() else {
                break;
            };
            match self.run_drained_item(item, flow, trigger_cfg) {
                IngestOutcome::Started(_) => launched += 1,
                IngestOutcome::Queued { .. } => {
                    // Hit quota reserve, cooldown, or concurrency cap mid-drain — stop bursting.
                    break;
                }
                IngestOutcome::Digested { .. }
                | IngestOutcome::Skipped { .. }
                | IngestOutcome::DroppedWhilePaused { .. } => {}
            }
        }
        launched
    }

    fn check_still_paused(&self, item: &QueuedEvent) -> PauseCheck {
        let now = self.host.clock.now_unix_secs();
        let active = self.active_counts(None);
        if active.total_runs >= self.config.budgets.max_concurrent_runs {
            return PauseCheck::StillPaused {
                new_retry_after: None,
                new_reason: None,
            };
        }

        let context_key = item
            .checkpoint
            .as_ref()
            .map(|c| c.context_key.as_str())
            .unwrap_or(item.coalesce_key.as_str());
        if self.is_context_busy(&item.flow_id, context_key) {
            return PauseCheck::StillPaused {
                new_retry_after: None,
                new_reason: Some(PauseReason::ContextBusy),
            };
        }

        // Fast-path check on the recorded pause reason.
        let power = self.host.power.state();
        match &item.reason {
            PauseReason::OnBattery
                if self.config.budgets.pause_code_on_battery && !power.on_power =>
            {
                return PauseCheck::StillPaused {
                    new_retry_after: None,
                    new_reason: None,
                };
            }
            PauseReason::ThermalThrottling
                if power.thermal >= self.config.budgets.thermal_pause_at =>
            {
                return PauseCheck::StillPaused {
                    new_retry_after: None,
                    new_reason: None,
                };
            }
            PauseReason::LowDiskSpace { required_bytes, .. }
                if power
                    .free_disk_bytes
                    .is_some_and(|free| free < *required_bytes) =>
            {
                return PauseCheck::StillPaused {
                    new_retry_after: None,
                    new_reason: None,
                };
            }
            PauseReason::ConcurrencyLimit {
                work_kind: WorkKind::Code,
            } if active.code_runs >= self.config.budgets.max_concurrent_code_runs => {
                return PauseCheck::StillPaused {
                    new_retry_after: None,
                    new_reason: None,
                };
            }
            PauseReason::CooldownActive { ends_at_unix } if now < *ends_at_unix => {
                return PauseCheck::StillPaused {
                    new_retry_after: Some(*ends_at_unix),
                    new_reason: None,
                };
            }
            PauseReason::QuietHours { ends_at_unix } if now < *ends_at_unix => {
                return PauseCheck::StillPaused {
                    new_retry_after: Some(*ends_at_unix),
                    new_reason: None,
                };
            }
            _ => {}
        }

        let (flow, guards) = {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(flow) = state.flows.get(&item.flow_id).cloned() else {
                return PauseCheck::StillPaused {
                    new_retry_after: None,
                    new_reason: None,
                };
            };
            (flow, state.persisted.guards.clone())
        };

        // Walk reachable nodes starting from checkpoint resume nodes (or trigger), traversing
        // THROUGH FluxOp / Approval / PluginAction nodes so downstream QuotaRouter or Agent
        // blockers are detected cleanly without pop-and-repause loops!
        let mut queue: VecDeque<NodeId> = match &item.checkpoint {
            Some(cp) if !cp.resume_nodes.is_empty() => cp.resume_nodes.iter().cloned().collect(),
            _ => VecDeque::from([item.trigger_node_id.clone()]),
        };
        let mut seen = HashSet::new();
        let vars = item
            .checkpoint
            .as_ref()
            .map(|cp| cp.variables.clone())
            .unwrap_or_else(|| initial_variables(&item.latest_event));

        while let Some(node_id) = queue.pop_front() {
            if !seen.insert(node_id.clone()) {
                continue;
            }
            let Some(node) = flow.node(&node_id) else {
                continue;
            };
            match &node.kind {
                NodeKind::Trigger(cfg) => {
                    for e in flow.outgoing_edges(&node_id, &cfg.output_port) {
                        queue.push_back(e.to.clone());
                    }
                }
                NodeKind::Guard(cfg) => {
                    match evaluate_guard(
                        cfg,
                        &flow.id,
                        context_key,
                        item.latest_event.origin_target.as_deref(),
                        &vars,
                        &guards,
                        self.host.clock.as_ref(),
                    ) {
                        GuardOutcome::QuietHours { ends_at_unix } => {
                            let safe_end = if ends_at_unix > now {
                                ends_at_unix
                            } else {
                                now.saturating_add(STALE_RETRY_BACKOFF_SECS)
                            };
                            return PauseCheck::StillPaused {
                                new_retry_after: Some(safe_end),
                                new_reason: Some(PauseReason::QuietHours {
                                    ends_at_unix: safe_end,
                                }),
                            };
                        }
                        GuardOutcome::Skip(GuardReject::CooldownActive { remaining_secs }) => {
                            let ends = now.saturating_add(remaining_secs.max(1));
                            return PauseCheck::StillPaused {
                                new_retry_after: Some(ends),
                                new_reason: Some(PauseReason::CooldownActive {
                                    ends_at_unix: ends,
                                }),
                            };
                        }
                        GuardOutcome::Pass => {
                            for e in flow.outgoing_edges(&node_id, "pass") {
                                queue.push_back(e.to.clone());
                            }
                        }
                        GuardOutcome::Skip(_) => return PauseCheck::Ready,
                    }
                }
                NodeKind::QuotaRouter(cfg) => {
                    let private_agents = PrivateAgentDirectory(self.host.agents.as_ref());
                    let agents: &dyn AgentDirectory = if is_private_run(&flow, &item.latest_event) {
                        &private_agents
                    } else {
                        self.host.agents.as_ref()
                    };
                    match evaluate_quota_router(
                        cfg,
                        &item.latest_event.trigger_id,
                        agents,
                        self.host.limits.as_ref(),
                        self.host.region.as_ref(),
                        self.host.power.as_ref(),
                        &self.config.budgets,
                        active,
                        now,
                    ) {
                        QuotaDecision::Pause { reason, .. } => {
                            let retry = crate::queue::retry_hint_of(&reason).map(|ts| {
                                if ts > now {
                                    ts
                                } else {
                                    now.saturating_add(STALE_RETRY_BACKOFF_SECS)
                                }
                            });
                            return PauseCheck::StillPaused {
                                new_retry_after: retry,
                                new_reason: Some(reason),
                            };
                        }
                        QuotaDecision::Selected { .. } => return PauseCheck::Ready,
                    }
                }
                NodeKind::Agent(cfg) => {
                    let work_kind = if cfg.sandbox == SandboxProfile::WorktreeCode {
                        WorkKind::Code
                    } else {
                        WorkKind::Chat
                    };
                    if let Some(reason) = check_system_resources(
                        self.host.power.as_ref(),
                        &self.config.budgets,
                        active,
                        work_kind,
                        cfg.sandbox == SandboxProfile::WorktreeCode,
                    ) {
                        return PauseCheck::StillPaused {
                            new_retry_after: None,
                            new_reason: Some(reason),
                        };
                    }
                    let agent_id = match &cfg.agent {
                        AgentSelection::Specific { agent_id } => Some(AgentId::new(agent_id)),
                        AgentSelection::FromRouter => item
                            .checkpoint
                            .as_ref()
                            .and_then(|c| c.selected_agent.clone().map(AgentId::new))
                            .or_else(|| self.host.agents.default_agent()),
                    };
                    let Some(agent_id) = agent_id else {
                        return PauseCheck::StillPaused {
                            new_retry_after: None,
                            new_reason: Some(PauseReason::NoReadyAgent),
                        };
                    };
                    if is_private_run(&flow, &item.latest_event)
                        && !self.host.agents.supports_private_sessions(&agent_id)
                    {
                        return PauseCheck::Ready;
                    }
                    let candidate = AgentCandidate {
                        agent_id: agent_id.as_str().to_string(),
                        reserve_5h_pct: DEFAULT_STANDALONE_RESERVE_5H_PCT,
                        reserve_7d_pct: None,
                    };
                    if let Err(reason) = select_candidate_agent(
                        &[candidate],
                        self.host.agents.as_ref(),
                        self.host.limits.as_ref(),
                        self.host.region.as_ref(),
                        now,
                    ) {
                        let retry = crate::queue::retry_hint_of(&reason).map(|ts| {
                            if ts > now {
                                ts
                            } else {
                                now.saturating_add(STALE_RETRY_BACKOFF_SECS)
                            }
                        });
                        return PauseCheck::StillPaused {
                            new_retry_after: retry,
                            new_reason: Some(reason),
                        };
                    }
                    return PauseCheck::Ready;
                }
                NodeKind::FluxOp(_) | NodeKind::Approval(_) | NodeKind::PluginAction(_) => {
                    for e in flow.edges.iter().filter(|e| e.from == node_id) {
                        queue.push_back(e.to.clone());
                    }
                }
            }
        }

        PauseCheck::Ready
    }

    fn matching_triggers(&self, event: &TriggerEvent) -> Vec<(Flow, NodeId, TriggerConfig)> {
        let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let mut out = Vec::new();
        for flow in state.flows.values() {
            if !flow.enabled {
                continue;
            }
            for node in &flow.nodes {
                if let NodeKind::Trigger(cfg) = &node.kind
                    && cfg.plugin_id == event.plugin_id
                    && cfg.trigger_id == event.trigger_id
                    && matches_trigger_settings(&cfg.settings, &event.payload)
                    && (event.scope == EventScope::Open
                        || filter_names_target(&cfg.settings, event.origin_target.as_deref()))
                {
                    out.push((flow.clone(), node.id.clone(), cfg.clone()));
                }
            }
        }
        out
    }

    #[allow(clippy::too_many_arguments)]
    fn ingest_for_flow(
        &self,
        flow: Flow,
        trigger_node_id: NodeId,
        trigger_cfg: TriggerConfig,
        event: &TriggerEvent,
        bypass_arrival_guards: bool,
        resume_checkpoint: Option<PausedCheckpoint>,
        preserved_coalesced_count: Option<u32>,
        already_pause_notified: bool,
        forced: bool,
    ) -> IngestOutcome {
        let now = self.host.clock.now_unix_secs();
        let context_key = resume_checkpoint
            .as_ref()
            .map(|c| c.context_key.clone())
            .unwrap_or_else(|| resolve_context_key(&flow.id, &trigger_cfg, event));

        // 1. Anti-loop: ignore own echoes before touching state.
        if !bypass_arrival_guards && trigger_cfg.filter_self && event.is_self_echo {
            return IngestOutcome::Skipped {
                reason: "filtered own echo (anti-loop)".into(),
            };
        }

        // 2. Kill switch, per-flow dedup, stale-on-arrival check, and in_flight crash record.
        let dedup_key = format!("{}\u{0000}{}", flow.id.as_str(), event.event_id);
        let (run_id, project_groups) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            if state.persisted.kill_switch {
                return IngestOutcome::Skipped {
                    reason: "kill switch active".into(),
                };
            }
            if !bypass_arrival_guards {
                if !state.persisted.dedup.record(dedup_key, now) {
                    return IngestOutcome::Skipped {
                        reason: "duplicate event_id".into(),
                    };
                }
                if is_stale_on_arrival(&trigger_cfg, event, now) && is_private_run(&flow, event) {
                    // A private run never reaches the digest: a stale event is dropped.
                    return IngestOutcome::Skipped {
                        reason: "stale private event dropped".into(),
                    };
                }
                if is_stale_on_arrival(&trigger_cfg, event, now) {
                    state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
                    let digest_id = format!("dig-{}", state.persisted.next_seq);
                    let entry = DigestEntry {
                        digest_id: digest_id.clone(),
                        flow_id: flow.id.clone(),
                        trigger_node_id,
                        coalesce_key: context_key,
                        reason: DigestReason::WhileFluxClosed,
                        added_at_unix: now,
                        coalesced_count: 1,
                        event: event.clone(),
                    };
                    push_digest_bounded(
                        &mut state.persisted.digest,
                        entry,
                        self.config.max_digest_entries,
                    );
                    let (snap, rev) = state.snapshot_for_save();
                    drop(state);
                    self.persist_best_effort(&snap, rev, "stale_digest");
                    self.emit_trace(TraceEvent::DigestEntryAdded {
                        digest_id: digest_id.clone(),
                        flow_id: flow.id.clone(),
                        event_id: event.event_id.clone(),
                        label: event.label.clone(),
                        reason: DigestReason::WhileFluxClosed,
                    });
                    self.host.notifier.notify(FlowNotification {
                        kind: NotificationKind::DigestReady,
                        flow_id: Some(flow.id.clone()),
                        title: "While Flux was closed".into(),
                        body: safe_summary(&format!(
                            "Stale event '{}' was added to the digest.",
                            event.label
                        )),
                        send_to_remote: true,
                        metadata: BTreeMap::from([
                            ("label".into(), event.label.clone()),
                            ("digest_id".into(), digest_id.clone()),
                        ]),
                    });
                    return IngestOutcome::Digested {
                        digest_id,
                        reason: DigestReason::WhileFluxClosed,
                    };
                }
            }

            let run_id = match &resume_checkpoint {
                Some(cp) => cp.run_id.clone(),
                None => {
                    state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
                    RunId::new(format!("run-{}", state.persisted.next_seq))
                }
            };
            let groups = state.project_groups.clone();
            let (snap, rev) = state.snapshot_for_save();
            drop(state);
            self.persist_best_effort(&snap, rev, "ingest_admit");
            (run_id, groups)
        };

        let initial_work_kind = resume_checkpoint
            .as_ref()
            .map_or(WorkKind::Chat, |c| c.work_kind);

        // 3. Atomic concurrency cap & per-context in-flight exclusion.
        let cancel = Arc::new(AtomicBool::new(false));
        if let Err(admit_err) = self.try_admit_run(
            run_id.clone(),
            flow.id.clone(),
            context_key.clone(),
            initial_work_kind,
            Arc::clone(&cancel),
            forced,
        ) {
            let reason = match admit_err {
                AdmitError::ConcurrencyLimit(wk) => PauseReason::ConcurrencyLimit { work_kind: wk },
                AdmitError::ContextBusy => PauseReason::ContextBusy,
            };
            let queue_key = if resume_checkpoint
                .as_ref()
                .is_some_and(|c| c.has_prior_steps)
            {
                format!("run:{}", run_id.as_str())
            } else {
                context_key
            };
            return self.pause_and_enqueue(
                &flow.id,
                &trigger_node_id,
                &queue_key,
                trigger_cfg.pause_policy,
                reason,
                event,
                false,
                resume_checkpoint,
                bypass_arrival_guards,
                preserved_coalesced_count,
            );
        }

        // Record in_flight crash-recovery marker before executing.
        self.record_in_flight(InFlightRun {
            run_id: run_id.clone(),
            flow_id: flow.id.clone(),
            trigger_node_id: trigger_node_id.clone(),
            coalesce_key: context_key.clone(),
            started_at_unix: now,
            event: event.clone(),
        });

        let resolved_project =
            resolve_flow_project(&flow.scope, &project_groups, &event.payload, None);

        let (mut ctx, start_nodes) = match resume_checkpoint {
            Some(cp) => {
                let mut security = cp.security;
                security.flow_full_autonomy_confirmed = flow.is_full_autonomy_valid();
                let resume_nodes = if cp.resume_nodes.is_empty() {
                    vec![trigger_node_id.clone()]
                } else {
                    cp.resume_nodes
                };
                let exec = RunExecution {
                    run_id: cp.run_id,
                    flow: flow.clone(),
                    project_groups,
                    event: event.clone(),
                    trigger_node_id: trigger_node_id.clone(),
                    trigger_cfg: trigger_cfg.clone(),
                    context_key: cp.context_key,
                    work_kind: cp.work_kind,
                    selected_agent: cp.selected_agent.map(AgentId::new),
                    selected_agent_reserve_5h: None,
                    resolved_project: cp.resolved_project.or(resolved_project),
                    active_worktrees: cp.active_worktrees,
                    security,
                    variables: cp.variables,
                    started_at_unix: cp.started_at_unix,
                    path: cp.path,
                    edges: cp.edges,
                    step_durations_ms: cp.step_durations_ms,
                    steps_io: Vec::new(),
                    simulated_approvals: Vec::new(),
                    pause_reason: None,
                    paused_at_nodes: Vec::new(),
                    did_send_action: cp.did_send_action,
                    has_prior_steps: cp.has_prior_steps,
                    is_drained: bypass_arrival_guards,
                    forced,
                    pause_notified: already_pause_notified,
                    dry_run: false,
                    dry_run_options: DryRunOptions::default(),
                    cancel,
                    private: is_private_run(&flow, event),
                    touched_private_target: cp.touched_private_target,
                };
                (exec, resume_nodes)
            }
            None => {
                let exec = RunExecution {
                    run_id: run_id.clone(),
                    flow: flow.clone(),
                    project_groups,
                    event: event.clone(),
                    trigger_node_id: trigger_node_id.clone(),
                    trigger_cfg: trigger_cfg.clone(),
                    context_key: context_key.clone(),
                    work_kind: WorkKind::Chat,
                    selected_agent: None,
                    selected_agent_reserve_5h: None,
                    resolved_project,
                    active_worktrees: Vec::new(),
                    security: RunSecurityContext::from_event(
                        event.source,
                        Some(event.plugin_id.clone()),
                        event.origin_target.clone(),
                        flow.is_full_autonomy_valid(),
                    ),
                    variables: initial_variables(event),
                    started_at_unix: now,
                    path: Vec::new(),
                    edges: Vec::new(),
                    step_durations_ms: Vec::new(),
                    steps_io: Vec::new(),
                    simulated_approvals: Vec::new(),
                    pause_reason: None,
                    paused_at_nodes: Vec::new(),
                    did_send_action: false,
                    has_prior_steps: false,
                    is_drained: bypass_arrival_guards,
                    forced,
                    pause_notified: already_pause_notified,
                    dry_run: false,
                    dry_run_options: DryRunOptions::default(),
                    cancel,
                    private: is_private_run(&flow, event),
                    touched_private_target: false,
                };
                (exec, vec![trigger_node_id.clone()])
            }
        };

        self.emit_trace(TraceEvent::RunStarted {
            run_id: run_id.clone(),
            flow_id: flow.id.clone(),
            event_id: event.event_id.clone(),
            dry_run: false,
            at_unix: now,
        });

        let (status, summary) = self.execute_from(&mut ctx, start_nodes);
        self.clear_in_flight(&run_id);
        self.unregister_active_run(&run_id);

        if status == RunStatus::Paused
            && let Some(reason) = ctx.pause_reason.clone()
        {
            let policy = ctx
                .path
                .iter()
                .rev()
                .find_map(|nid| match ctx.flow.node(nid).map(|n| &n.kind) {
                    Some(NodeKind::QuotaRouter(cfg)) => cfg.pause_policy,
                    _ => None,
                })
                .unwrap_or(trigger_cfg.pause_policy);

            // If external/agent steps already ran before the pause, save a mid-run checkpoint
            // under a run-scoped key so resuming continues at the paused node without re-running
            // upstream side effects.
            let (queue_key, checkpoint) = if ctx.has_prior_steps {
                (
                    format!("run:{}", ctx.run_id.as_str()),
                    Some(ctx.to_checkpoint()),
                )
            } else {
                (ctx.context_key.clone(), None)
            };

            let outcome = self.pause_and_enqueue(
                &flow.id,
                &trigger_node_id,
                &queue_key,
                policy,
                reason,
                event,
                !ctx.pause_notified,
                checkpoint,
                bypass_arrival_guards,
                preserved_coalesced_count,
            );
            self.finalize_real_run(&ctx, RunStatus::Paused, summary);
            return outcome;
        }

        if status != RunStatus::WaitingApproval {
            self.finalize_real_run(&ctx, status, summary);
        } else {
            self.record_io_snapshot(RunIoSnapshot {
                run_id: ctx.run_id.clone(),
                flow_id: ctx.flow.id.clone(),
                dry_run: false,
                steps: ctx.steps_io.clone(),
                private: ctx.private,
            });
        }

        IngestOutcome::Started(run_id)
    }

    fn enqueue_checkpoint(
        &self,
        ctx: &RunExecution,
        checkpoint: PausedCheckpoint,
        policy: PausePolicy,
        reason: PauseReason,
        notify: bool,
    ) {
        let queue_key = format!("run:{}", ctx.run_id.as_str());
        let _ = self.pause_and_enqueue(
            &ctx.flow.id,
            &ctx.trigger_node_id,
            &queue_key,
            policy,
            reason,
            &ctx.event,
            notify,
            Some(checkpoint),
            true,
            Some(1),
        );
    }

    #[allow(clippy::too_many_arguments)]
    fn pause_and_enqueue(
        &self,
        flow_id: &FlowId,
        trigger_node_id: &NodeId,
        context_key: &str,
        policy: PausePolicy,
        reason: PauseReason,
        event: &TriggerEvent,
        notify: bool,
        checkpoint: Option<PausedCheckpoint>,
        front: bool,
        preserved_count: Option<u32>,
    ) -> IngestOutcome {
        let now = self.host.clock.now_unix_secs();
        let (result, evicted_digest, mut evicted_worktrees, snapshot, rev, private) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let private = event.scope == EventScope::Private
                || state.flows.get(flow_id).is_some_and(|f| f.private);
            let res = state.persisted.paused_queue.enqueue(
                flow_id.clone(),
                trigger_node_id.clone(),
                context_key.to_string(),
                policy,
                reason.clone(),
                event.clone(),
                now,
                self.config.max_queue_per_flow,
                checkpoint,
                front,
                preserved_count,
            );
            let (evicted_digest, evicted_worktrees) = match &res {
                // A private run's evicted event is dropped, never digested.
                EnqueueResult::Queued {
                    evicted: Some(old), ..
                } if old.latest_event.scope == EventScope::Private
                    || state.flows.get(&old.flow_id).is_some_and(|f| f.private) =>
                {
                    let wt = old
                        .checkpoint
                        .as_ref()
                        .map(|cp| cp.active_worktrees.clone())
                        .unwrap_or_default();
                    (None, wt)
                }
                EnqueueResult::Queued {
                    evicted: Some(old), ..
                } => {
                    state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
                    let digest_id = format!("dig-{}", state.persisted.next_seq);
                    let entry = DigestEntry {
                        digest_id,
                        flow_id: old.flow_id.clone(),
                        trigger_node_id: old.trigger_node_id.clone(),
                        coalesce_key: old.coalesce_key.clone(),
                        reason: DigestReason::QueueOverflow,
                        added_at_unix: now,
                        coalesced_count: old.coalesced_count,
                        event: old.latest_event.clone(),
                    };
                    push_digest_bounded(
                        &mut state.persisted.digest,
                        entry.clone(),
                        self.config.max_digest_entries,
                    );
                    let wt = old
                        .checkpoint
                        .as_ref()
                        .map(|cp| cp.active_worktrees.clone())
                        .unwrap_or_default();
                    (Some(entry), wt)
                }
                _ => (None, Vec::new()),
            };
            let (snap, rev) = state.snapshot_for_save();
            (res, evicted_digest, evicted_worktrees, snap, rev, private)
        };
        if !evicted_worktrees.is_empty() {
            self.cleanup_run_worktrees(&mut evicted_worktrees);
        }

        if let Some(entry) = evicted_digest {
            self.emit_trace(TraceEvent::DigestEntryAdded {
                digest_id: entry.digest_id.clone(),
                flow_id: entry.flow_id.clone(),
                event_id: entry.event.event_id,
                label: entry.event.label.clone(),
                reason: DigestReason::QueueOverflow,
            });
            self.host.notifier.notify(FlowNotification {
                kind: NotificationKind::DigestReady,
                flow_id: Some(entry.flow_id),
                title: "Pause queue full".into(),
                body: safe_summary(&format!(
                    "Oldest queued event '{}' was moved to the digest.",
                    entry.event.label
                )),
                send_to_remote: true,
                metadata: BTreeMap::from([
                    ("label".into(), entry.event.label),
                    ("digest_id".into(), entry.digest_id),
                ]),
            });
        }

        match result {
            EnqueueResult::Queued {
                coalesced_count, ..
            } => {
                self.persist_best_effort(&snapshot, rev, "pause_and_enqueue");
                self.emit_trace(TraceEvent::EventQueued {
                    flow_id: flow_id.clone(),
                    coalesce_key: context_key.to_string(),
                    coalesced_count,
                    reason: reason.clone(),
                });
                if notify && !private {
                    self.notify_pause(flow_id, &reason);
                }
                self.sync_keep_awake();
                self.notify_service();
                IngestOutcome::Queued {
                    flow_id: flow_id.clone(),
                    coalesce_key: context_key.to_string(),
                    coalesced_count,
                    reason,
                }
            }
            EnqueueResult::Dropped => {
                self.emit_trace(TraceEvent::EventDroppedWhilePaused {
                    flow_id: flow_id.clone(),
                    event_id: event.event_id.clone(),
                    reason: reason.clone(),
                });
                IngestOutcome::DroppedWhilePaused { reason }
            }
        }
    }

    fn notify_pause(&self, flow_id: &FlowId, reason: &PauseReason) {
        let mut metadata = BTreeMap::new();
        let (kind, title, body) = match reason {
            PauseReason::QuotaExhausted { resets_at_unix } => {
                if let Some(ts) = resets_at_unix {
                    metadata.insert("resets_at_unix".into(), ts.to_string());
                }
                (
                    NotificationKind::QuotaPaused,
                    "Automation paused: quota reserve reached".to_string(),
                    match resets_at_unix {
                        Some(ts) => format!("Waiting until quota window resets (unix {ts})."),
                        None => "Waiting for quota window reset.".to_string(),
                    },
                )
            }
            PauseReason::RegionBlocked { country } => {
                if let Some(code) = country {
                    metadata.insert("country".into(), code.clone());
                }
                (
                    NotificationKind::RegionBlocked,
                    "Automation paused: country blocked".to_string(),
                    match country {
                        Some(code) => format!("All candidate agents are blocked in {code}."),
                        None => {
                            "All candidate agents are blocked (unknown IP country).".to_string()
                        }
                    },
                )
            }
            PauseReason::OnBattery => (
                NotificationKind::ResourcePaused,
                "Code automation paused on battery".to_string(),
                "Waiting for power adapter to run code tasks.".to_string(),
            ),
            PauseReason::ThermalThrottling => (
                NotificationKind::ResourcePaused,
                "Automation paused: high temperature".to_string(),
                "Waiting for the computer to cool down.".to_string(),
            ),
            PauseReason::LowDiskSpace {
                available_bytes,
                required_bytes,
            } => {
                metadata.insert("available_bytes".into(), available_bytes.to_string());
                metadata.insert("required_bytes".into(), required_bytes.to_string());
                (
                    NotificationKind::ResourcePaused,
                    "Automation paused: low disk space".to_string(),
                    format!(
                        "Worktree requires {} GiB free, only {} GiB available.",
                        required_bytes / (1024 * 1024 * 1024),
                        available_bytes / (1024 * 1024 * 1024),
                    ),
                )
            }
            PauseReason::RegionChecking
            | PauseReason::NoReadyAgent
            | PauseReason::ConcurrencyLimit { .. }
            | PauseReason::ContextBusy
            | PauseReason::CooldownActive { .. }
            | PauseReason::QuietHours { .. } => return,
        };

        self.host.notifier.notify(FlowNotification {
            kind,
            flow_id: Some(flow_id.clone()),
            title,
            body,
            send_to_remote: true,
            metadata,
        });
    }

    /// Removes temporary worktrees marked `cleanup_on_finish` once a run reaches a terminal state.
    fn cleanup_run_worktrees(&self, worktrees: &mut Vec<(PathBuf, PathBuf, bool)>) {
        for (repo_root, wt_path, cleanup) in worktrees.drain(..) {
            if cleanup && let Err(err) = self.host.flux_ops.cleanup_worktree(&repo_root, &wt_path) {
                log::warn!(
                    "Failed to clean up automation worktree {}: {err}",
                    wt_path.display()
                );
            }
        }
    }

    /// Executes the DAG starting from `initial_nodes`, cleaning up temporary worktrees on terminal
    /// exit (preserving them while paused or awaiting human approval).
    fn execute_from(
        &self,
        ctx: &mut RunExecution,
        initial_nodes: Vec<NodeId>,
    ) -> (RunStatus, String) {
        let outcome = self.execute_from_inner(ctx, initial_nodes);
        if !ctx.dry_run && !matches!(outcome.0, RunStatus::WaitingApproval | RunStatus::Paused) {
            self.cleanup_run_worktrees(&mut ctx.active_worktrees);
        }
        outcome
    }

    fn execute_from_inner(
        &self,
        ctx: &mut RunExecution,
        initial_nodes: Vec<NodeId>,
    ) -> (RunStatus, String) {
        let mut queue: VecDeque<NodeId> = initial_nodes.into_iter().collect();
        let mut visited: HashSet<NodeId> = HashSet::new();
        let mut steps = 0usize;
        let mut saw_skip = false;

        while let Some(node_id) = queue.pop_front() {
            // Dry-run works even while the kill switch is active so users can test flows safely.
            if !ctx.dry_run && (ctx.cancel.load(Ordering::SeqCst) || self.is_kill_switch_active()) {
                return (RunStatus::Cancelled, "Stopped by kill switch".into());
            }
            if !visited.insert(node_id.clone()) {
                continue;
            }
            steps += 1;
            if steps > MAX_STEPS_PER_RUN {
                return (
                    RunStatus::Failed,
                    format!("Exceeded maximum step budget ({MAX_STEPS_PER_RUN})"),
                );
            }

            let Some(node) = ctx.flow.node(&node_id).cloned() else {
                return (RunStatus::Failed, format!("Unknown node '{node_id}'"));
            };

            ctx.path.push(node_id.clone());
            self.emit_trace(TraceEvent::NodeStarted {
                run_id: ctx.run_id.clone(),
                flow_id: ctx.flow.id.clone(),
                node_id: node_id.clone(),
                dry_run: ctx.dry_run,
            });

            let remaining_siblings: Vec<NodeId> = queue.iter().cloned().collect();
            let step_start = Instant::now();
            let outcome = self.execute_node(ctx, &node, &remaining_siblings);
            let dur_ms = step_start.elapsed().as_millis() as u64;
            ctx.step_durations_ms.push((node_id.clone(), dur_ms));

            match outcome {
                StepOutcome::Next {
                    port,
                    input,
                    output,
                } => {
                    set_node_output(&mut ctx.variables, &node_id, output.clone());
                    ctx.steps_io.push(StepIoRecord {
                        node_id: node_id.clone(),
                        input,
                        output,
                        duration_ms: dur_ms,
                        port_taken: Some(port.clone()),
                        error: None,
                    });
                    self.emit_trace(TraceEvent::NodeFinished {
                        run_id: ctx.run_id.clone(),
                        flow_id: ctx.flow.id.clone(),
                        node_id: node_id.clone(),
                        duration_ms: dur_ms,
                        port: Some(port.clone()),
                        dry_run: ctx.dry_run,
                    });
                    for next in self.follow_edges(ctx, &node_id, &port) {
                        queue.push_back(next);
                    }
                }
                StepOutcome::Skipped {
                    port,
                    reason,
                    input,
                } => {
                    saw_skip = true;
                    let output = json!({ "skipped": true, "reason": reason });
                    set_node_output(&mut ctx.variables, &node_id, output.clone());
                    ctx.steps_io.push(StepIoRecord {
                        node_id: node_id.clone(),
                        input,
                        output,
                        duration_ms: dur_ms,
                        port_taken: Some(port.clone()),
                        error: None,
                    });
                    self.emit_trace(TraceEvent::NodeFinished {
                        run_id: ctx.run_id.clone(),
                        flow_id: ctx.flow.id.clone(),
                        node_id: node_id.clone(),
                        duration_ms: dur_ms,
                        port: Some(port.clone()),
                        dry_run: ctx.dry_run,
                    });
                    for next in self.follow_edges(ctx, &node_id, &port) {
                        queue.push_back(next);
                    }
                }
                StepOutcome::Paused {
                    reason,
                    pause_port,
                    input,
                } => {
                    let output = json!({ "paused": true, "reason": reason });
                    set_node_output(&mut ctx.variables, &node_id, output.clone());
                    ctx.steps_io.push(StepIoRecord {
                        node_id: node_id.clone(),
                        input,
                        output,
                        duration_ms: dur_ms,
                        port_taken: pause_port.clone(),
                        error: None,
                    });
                    self.emit_trace(TraceEvent::NodePaused {
                        run_id: ctx.run_id.clone(),
                        flow_id: ctx.flow.id.clone(),
                        node_id: node_id.clone(),
                        dry_run: ctx.dry_run,
                    });
                    ctx.pause_reason = Some(reason.clone());
                    // Checkpoint resume_nodes: paused node itself + any sibling fan-out nodes.
                    let mut resume_nodes = vec![node_id.clone()];
                    resume_nodes.extend(remaining_siblings);
                    ctx.paused_at_nodes = resume_nodes;

                    // Execute wired `"pause"` notification branch ONLY on first pause (never
                    // repeating on re-pause loops).
                    if let Some(port) = pause_port
                        && !ctx.pause_notified
                    {
                        let pause_targets = self.follow_edges(ctx, &node_id, &port);
                        for target_id in pause_targets {
                            if let Some(target_node) = ctx.flow.node(&target_id).cloned()
                                && matches!(
                                    target_node.kind,
                                    NodeKind::FluxOp(FluxOpConfig::Notify { .. })
                                        | NodeKind::PluginAction(_)
                                )
                                && visited.insert(target_id.clone())
                            {
                                ctx.path.push(target_id.clone());
                                self.emit_trace(TraceEvent::NodeStarted {
                                    run_id: ctx.run_id.clone(),
                                    flow_id: ctx.flow.id.clone(),
                                    node_id: target_id.clone(),
                                    dry_run: ctx.dry_run,
                                });
                                let p_start = Instant::now();
                                let p_out = self.execute_node(ctx, &target_node, &[]);
                                let p_dur = p_start.elapsed().as_millis() as u64;
                                ctx.step_durations_ms.push((target_id.clone(), p_dur));
                                if let StepOutcome::Next {
                                    port,
                                    input,
                                    output,
                                } = p_out
                                {
                                    ctx.steps_io.push(StepIoRecord {
                                        node_id: target_id.clone(),
                                        input,
                                        output,
                                        duration_ms: p_dur,
                                        port_taken: Some(port.clone()),
                                        error: None,
                                    });
                                    self.emit_trace(TraceEvent::NodeFinished {
                                        run_id: ctx.run_id.clone(),
                                        flow_id: ctx.flow.id.clone(),
                                        node_id: target_id,
                                        duration_ms: p_dur,
                                        port: Some(port),
                                        dry_run: ctx.dry_run,
                                    });
                                }
                            }
                        }
                    }

                    return (
                        RunStatus::Paused,
                        format!("Paused ({:?}) on {}", reason, node.title),
                    );
                }
                StepOutcome::WaitingApproval { input, output } => {
                    ctx.steps_io.push(StepIoRecord {
                        node_id: node_id.clone(),
                        input,
                        output,
                        duration_ms: dur_ms,
                        port_taken: None,
                        error: None,
                    });
                    return (
                        RunStatus::WaitingApproval,
                        format!("Waiting for approval on {}", node.title),
                    );
                }
                StepOutcome::Failed {
                    sanitized_summary,
                    full_error,
                    input,
                } => {
                    // Full error stays ONLY in RAM (Inspector Data tab); flow-runs.jsonl gets ONLY
                    // the sanitized category summary so plaintext correspondence can never leak.
                    ctx.steps_io.push(StepIoRecord {
                        node_id: node_id.clone(),
                        input,
                        output: Value::Null,
                        duration_ms: dur_ms,
                        port_taken: None,
                        error: Some(full_error),
                    });
                    return (RunStatus::Failed, sanitized_summary);
                }
                StepOutcome::Cancelled => {
                    return (RunStatus::Cancelled, "Stopped by kill switch".into());
                }
            }
        }

        if saw_skip && !ctx.did_send_action && ctx.path.len() <= 2 {
            (
                RunStatus::Skipped,
                format!("Skipped by guard ({})", ctx.event.label),
            )
        } else {
            (
                RunStatus::Completed,
                format!("Completed {} ({} steps)", ctx.event.label, ctx.path.len()),
            )
        }
    }

    fn execute_node(
        &self,
        ctx: &mut RunExecution,
        node: &Node,
        remaining_siblings: &[NodeId],
    ) -> StepOutcome {
        match &node.kind {
            NodeKind::Trigger(cfg) => StepOutcome::Next {
                port: cfg.output_port.clone(),
                input: Value::Null,
                output: ctx.event.payload.clone(),
            },
            NodeKind::Guard(cfg) => {
                let forced_cfg;
                let cfg = if ctx.forced {
                    forced_cfg = forced_guard(cfg);
                    &forced_cfg
                } else {
                    cfg
                };
                let tracker = {
                    let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                    state.persisted.guards.clone()
                };
                let input = json!({
                    "context_key": ctx.context_key,
                    "origin_target": ctx.event.origin_target,
                });
                match evaluate_guard(
                    cfg,
                    &ctx.flow.id,
                    &ctx.context_key,
                    ctx.event.origin_target.as_deref(),
                    &ctx.variables,
                    &tracker,
                    self.host.clock.as_ref(),
                ) {
                    GuardOutcome::Pass => StepOutcome::Next {
                        port: "pass".into(),
                        input,
                        output: json!({ "allowed": true }),
                    },
                    // While draining a queued event, an active cooldown waits until expiry instead
                    // of dropping the queued task (ADR-045).
                    GuardOutcome::Skip(GuardReject::CooldownActive { remaining_secs })
                        if ctx.is_drained && !ctx.dry_run =>
                    {
                        let ends_at_unix = self
                            .host
                            .clock
                            .now_unix_secs()
                            .saturating_add(remaining_secs.max(1));
                        StepOutcome::Paused {
                            reason: PauseReason::CooldownActive { ends_at_unix },
                            pause_port: None,
                            input,
                        }
                    }
                    GuardOutcome::Skip(reject) => StepOutcome::Skipped {
                        port: "skip".into(),
                        reason: reject.to_string(),
                        input,
                    },
                    GuardOutcome::QuietHours { ends_at_unix } => StepOutcome::Paused {
                        reason: PauseReason::QuietHours { ends_at_unix },
                        pause_port: None,
                        input,
                    },
                }
            }
            NodeKind::QuotaRouter(cfg) => {
                let forced_cfg;
                let cfg = if ctx.forced {
                    forced_cfg = forced_router(cfg);
                    &forced_cfg
                } else {
                    cfg
                };
                let now = self.host.clock.now_unix_secs();
                let active = if ctx.dry_run {
                    ActiveCounts::default()
                } else {
                    self.active_counts(Some(&ctx.run_id))
                };
                let input = json!({
                    "trigger_id": ctx.event.trigger_id,
                    "candidates": cfg.agents.iter().map(|c| &c.agent_id).collect::<Vec<_>>(),
                });
                if !ctx.dry_run {
                    // The choice needs today's limits, not an hours-old snapshot.
                    let candidates: Vec<AgentId> = cfg.agents.iter().map(|c| c.id()).collect();
                    self.host
                        .limits
                        .refresh_stale(&candidates, ROUTER_LIMITS_WAIT);
                }
                let private_agents = PrivateAgentDirectory(self.host.agents.as_ref());
                let agents: &dyn AgentDirectory = if ctx.private {
                    &private_agents
                } else {
                    self.host.agents.as_ref()
                };
                match evaluate_quota_router(
                    cfg,
                    &ctx.event.trigger_id,
                    agents,
                    self.host.limits.as_ref(),
                    self.host.region.as_ref(),
                    self.host.power.as_ref(),
                    &self.run_budgets(ctx.forced),
                    active,
                    now,
                ) {
                    QuotaDecision::Selected {
                        agent_id,
                        work_kind,
                        output_port,
                    } => {
                        if !ctx.dry_run
                            && work_kind == WorkKind::Code
                            && !self.try_upgrade_to_code(&ctx.run_id, ctx.forced)
                        {
                            return StepOutcome::Paused {
                                reason: PauseReason::ConcurrencyLimit {
                                    work_kind: WorkKind::Code,
                                },
                                pause_port: Some("pause".into()),
                                input,
                            };
                        }
                        let reserve = cfg
                            .agents
                            .iter()
                            .find(|c| c.agent_id == agent_id.as_str())
                            .map(|c| c.reserve_5h_pct);
                        ctx.selected_agent = Some(agent_id.clone());
                        ctx.selected_agent_reserve_5h = reserve;
                        ctx.work_kind = work_kind;
                        let out = json!({
                            "selected_agent": agent_id.as_str(),
                            "work_kind": work_kind,
                            "route": output_port,
                        });
                        set_var(&mut ctx.variables, "router", out.clone());
                        self.emit_trace(TraceEvent::AgentSelected {
                            run_id: ctx.run_id.clone(),
                            flow_id: ctx.flow.id.clone(),
                            node_id: node.id.clone(),
                            agent_id: agent_id.as_str().to_string(),
                            dry_run: ctx.dry_run,
                        });
                        StepOutcome::Next {
                            port: output_port,
                            input,
                            output: out,
                        }
                    }
                    QuotaDecision::Pause { reason, .. } => StepOutcome::Paused {
                        reason,
                        pause_port: Some("pause".into()),
                        input,
                    },
                }
            }
            NodeKind::Agent(cfg) => self.execute_agent_node(ctx, node, cfg),
            NodeKind::Approval(cfg) => {
                self.execute_approval_node(ctx, node, cfg, remaining_siblings)
            }
            NodeKind::PluginAction(cfg) => {
                self.execute_plugin_action_node(ctx, node, cfg, remaining_siblings)
            }
            NodeKind::FluxOp(cfg) => self.execute_flux_op_node(ctx, node, cfg),
        }
    }

    fn execute_agent_node(
        &self,
        ctx: &mut RunExecution,
        node: &Node,
        cfg: &AgentNodeConfig,
    ) -> StepOutcome {
        let now = self.host.clock.now_unix_secs();
        let agent_id = match &cfg.agent {
            AgentSelection::Specific { agent_id } => Some(AgentId::new(agent_id.clone())),
            AgentSelection::FromRouter => ctx
                .selected_agent
                .clone()
                .or_else(|| self.host.agents.default_agent()),
        };

        let rendered_prompt = render_str(&cfg.prompt, &ctx.variables);
        let input = json!({
            "agent": agent_id.as_ref().map(|a| a.as_str()),
            "sandbox": cfg.sandbox,
            "prompt": rendered_prompt,
        });

        let Some(agent_id) = agent_id else {
            return StepOutcome::Paused {
                reason: PauseReason::NoReadyAgent,
                pause_port: None,
                input,
            };
        };

        if ctx.private && !self.host.agents.supports_private_sessions(&agent_id) {
            let msg = format!(
                "Agent \"{}\" is not available for private/hidden-chat automations yet.",
                agent_id.as_str()
            );
            return StepOutcome::Failed {
                sanitized_summary: msg.clone(),
                full_error: msg,
                input,
            };
        }

        // Enforce enabled, ready, region, AND quota reserve even on standalone/pinned Agent nodes.
        let reserve_pct = if ctx.forced {
            0
        } else if ctx.selected_agent.as_ref() == Some(&agent_id) {
            ctx.selected_agent_reserve_5h
                .unwrap_or(DEFAULT_STANDALONE_RESERVE_5H_PCT)
        } else {
            DEFAULT_STANDALONE_RESERVE_5H_PCT
        };
        let candidate = AgentCandidate {
            agent_id: agent_id.as_str().to_string(),
            reserve_5h_pct: reserve_pct,
            reserve_7d_pct: None,
        };
        if let Err(reason) = select_candidate_agent(
            &[candidate],
            self.host.agents.as_ref(),
            self.host.limits.as_ref(),
            self.host.region.as_ref(),
            now,
        ) {
            return StepOutcome::Paused {
                reason,
                pause_port: None,
                input,
            };
        }

        // Enforce system budgets even when a flow has no upstream QuotaRouter.
        let work_kind = if cfg.sandbox == SandboxProfile::WorktreeCode {
            WorkKind::Code
        } else {
            WorkKind::Chat
        };
        let active = if ctx.dry_run {
            ActiveCounts::default()
        } else {
            self.active_counts(Some(&ctx.run_id))
        };
        if let Some(reason) = check_system_resources(
            self.host.power.as_ref(),
            &self.run_budgets(ctx.forced),
            active,
            work_kind,
            cfg.sandbox == SandboxProfile::WorktreeCode,
        ) {
            return StepOutcome::Paused {
                reason,
                pause_port: None,
                input,
            };
        }
        if !ctx.dry_run
            && work_kind == WorkKind::Code
            && ctx.work_kind != WorkKind::Code
            && !self.try_upgrade_to_code(&ctx.run_id, ctx.forced)
        {
            return StepOutcome::Paused {
                reason: PauseReason::ConcurrencyLimit {
                    work_kind: WorkKind::Code,
                },
                pause_port: None,
                input,
            };
        }

        // Check reusable session BEFORE computing policy so any prior foreign-text taint in the
        // session history is inherited by this run (ADR-045).
        let session_key = (
            ctx.flow.id.clone(),
            node.id.clone(),
            ctx.context_key.clone(),
        );
        // A private step always starts a fresh session that is closed after it (plugin API 0.9).
        let reuse_session = cfg.reuse_session && !ctx.private;
        let (resume_session_id, inherited_taint) = if !ctx.dry_run && reuse_session {
            let state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            match state
                .reusable_sessions
                .get(&session_key)
                .filter(|s| s.agent_id == agent_id && (s.live || s.resumable))
            {
                Some(s) => (Some(s.session_id.clone()), s.tainted),
                None => (None, false),
            }
        } else {
            (None, false)
        };
        if inherited_taint {
            ctx.security.mark_tainted();
        }

        let policy = effective_agent_policy(
            &ctx.security,
            cfg.sandbox,
            cfg.allow_git_push,
            &cfg.protected_branches,
        );

        // Any agent running invalidates upstream human-approval grants, and WorktreeCode marks the
        // run as having code-write capability (monotonically).
        ctx.security.invalidate_human_approval();
        if cfg.sandbox == SandboxProfile::WorktreeCode {
            ctx.security.did_write_code = true;
            ctx.work_kind = WorkKind::Code;
        }
        ctx.selected_agent = Some(agent_id.clone());

        let project_path = if cfg.project_override.is_some() {
            resolve_flow_project(
                &ctx.flow.scope,
                &ctx.project_groups,
                &ctx.event.payload,
                cfg.project_override.as_deref(),
            )
            .or_else(|| ctx.resolved_project.clone())
        } else {
            ctx.resolved_project.clone().or_else(|| {
                resolve_flow_project(
                    &ctx.flow.scope,
                    &ctx.project_groups,
                    &ctx.event.payload,
                    None,
                )
            })
        };

        if ctx.dry_run {
            let port = cfg
                .branches
                .first()
                .cloned()
                .unwrap_or_else(|| cfg.default_port.clone());
            let output = json!({
                "dry_run": true,
                "agent_id": agent_id.as_str(),
                "mode_role": policy.mode_role,
                "allow_git_push": policy.allow_git_push,
                "project_path": project_path.as_ref().map(|p| p.display().to_string()),
                "text": format!("[dry-run simulated output from {}]", agent_id.as_str()),
                "chosen_branch": port,
            });
            return StepOutcome::Next {
                port,
                input,
                output,
            };
        }

        let request = AgentRunRequest {
            run_id: ctx.run_id.clone(),
            flow_id: ctx.flow.id.clone(),
            node_id: node.id.clone(),
            agent_id: agent_id.clone(),
            resume_session_id,
            project_path,
            prompt: rendered_prompt,
            policy,
            flow_full_autonomy_confirmed: ctx.security.flow_full_autonomy_confirmed,
            max_turns: cfg.max_turns,
            timeout: Duration::from_secs(cfg.timeout_secs.max(1)),
            model: cfg.model.clone(),
            effort: cfg.effort.clone(),
            branches: cfg.branches.clone(),
            cancel: Arc::clone(&ctx.cancel),
            private: ctx.private,
            attachments: ctx.event.attachments.clone(),
        };

        match self.host.runner.run(request) {
            Ok(result) => {
                if !reuse_session && !result.session_id.is_empty() {
                    self.host
                        .runner
                        .close_session(&agent_id, &result.session_id);
                }
                if ctx.cancel.load(Ordering::SeqCst) || self.is_kill_switch_active() {
                    return StepOutcome::Cancelled;
                }
                ctx.has_prior_steps = true;
                if result.read_foreign_text {
                    ctx.security.mark_tainted();
                }
                if result.sent_outbound_write {
                    ctx.did_send_action = true;
                }
                if reuse_session && !result.session_id.is_empty() {
                    let caps = self.host.agents.capabilities(&agent_id);
                    let used_at = self.host.clock.now_unix_secs();
                    let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                    let prev_tainted = state
                        .reusable_sessions
                        .get(&session_key)
                        .is_some_and(|s| s.tainted);
                    state.reusable_sessions.insert(
                        session_key,
                        TrackedSession {
                            agent_id: agent_id.clone(),
                            session_id: result.session_id.clone(),
                            last_used_unix: used_at,
                            live: true,
                            resumable: caps.history,
                            tainted: prev_tainted || ctx.security.tainted_by_foreign_text,
                        },
                    );
                }

                let port = result
                    .chosen_branch
                    .as_ref()
                    .filter(|b| cfg.branches.is_empty() || cfg.branches.contains(b))
                    .cloned()
                    .unwrap_or_else(|| cfg.default_port.clone());

                let output = json!({
                    "agent_id": agent_id.as_str(),
                    "session_id": result.session_id,
                    "cwd": result.cwd.as_ref().map(|p| p.display().to_string()),
                    "text": result.text,
                    "structured": result.structured,
                    "chosen_branch": result.chosen_branch,
                    "turns_used": result.turns_used,
                    "changed_files": result.changed_files,
                });
                StepOutcome::Next {
                    port,
                    input,
                    output,
                }
            }
            Err(err) => {
                if ctx.cancel.load(Ordering::SeqCst) {
                    StepOutcome::Cancelled
                } else {
                    StepOutcome::Failed {
                        sanitized_summary: format!("Node '{}' failed (agent error)", node.title),
                        full_error: err,
                        input,
                    }
                }
            }
        }
    }

    fn execute_approval_node(
        &self,
        ctx: &mut RunExecution,
        node: &Node,
        cfg: &crate::model::ApprovalConfig,
        remaining_siblings: &[NodeId],
    ) -> StepOutcome {
        let title = if cfg.title_template.is_empty() {
            node.title.clone()
        } else {
            render_str(&cfg.title_template, &ctx.variables)
        };
        let channel = render_str(&cfg.channel_template, &ctx.variables);
        let rendered_target = {
            let rendered = render_str(&cfg.target_template, &ctx.variables);
            if rendered.trim().is_empty() {
                None
            } else {
                Some(rendered)
            }
        };
        let (approval_plugin_id, target) =
            self.resolve_approval_destination(ctx, node, rendered_target);
        let draft_text = render_str(&cfg.body_template, &ctx.variables);
        let input = json!({
            "title": title,
            "channel": channel,
            "target": target,
            "draft_text": draft_text,
        });

        match evaluate_outbound_write(
            &ctx.security,
            true,
            cfg.mode,
            &approval_plugin_id,
            target.as_deref(),
            Some(&draft_text),
        ) {
            ApprovalDecision::AutoApprove | ApprovalDecision::AutoApproveByGrant => {
                let output = json!({
                    "approved_by_human": false,
                    "auto_approved": true,
                    "text": draft_text,
                    "target": target,
                });
                set_var(&mut ctx.variables, "approved", output.clone());
                StepOutcome::Next {
                    port: "approved".into(),
                    input,
                    output,
                }
            }
            ApprovalDecision::RequireApproval { reason } => {
                let now = self.host.clock.now_unix_secs();
                let expires_at_unix = approval_expiry(&ctx.trigger_cfg.pause_policy, now);
                let approval_private = is_private_approval(ctx, target.as_deref());
                let summary = ApprovalSummary {
                    approval_id: self.next_id("appr"),
                    run_id: ctx.run_id.clone(),
                    flow_id: ctx.flow.id.clone(),
                    node_id: node.id.clone(),
                    title,
                    channel,
                    target: target.clone(),
                    draft_text: draft_text.clone(),
                    allow_edit: cfg.allow_edit,
                    reason: reason.as_str().to_string(),
                    created_at_unix: now,
                    expires_at_unix,
                    agent_id: ctx.selected_agent.as_ref().map(|a| a.as_str().to_string()),
                    tainted: ctx.security.tainted_by_foreign_text,
                    private: approval_private,
                    plugin_id: Some(approval_plugin_id),
                };

                if ctx.dry_run {
                    ctx.simulated_approvals.push(summary.clone());
                    self.emit_trace(TraceEvent::ApprovalRequested {
                        approval: summary,
                        dry_run: true,
                    });
                    let port = if ctx.dry_run_options.simulate_approval_reject {
                        "rejected"
                    } else {
                        "approved"
                    };
                    let output = json!({
                        "dry_run": true,
                        "would_require_approval": true,
                        "simulated_choice": port,
                        "reason": reason.as_str(),
                        "text": draft_text,
                    });
                    return StepOutcome::Next {
                        port: port.into(),
                        input,
                        output,
                    };
                }

                let checkpoint = PendingApproval {
                    summary: summary.clone(),
                    context_key: ctx.context_key.clone(),
                    work_kind: ctx.work_kind,
                    selected_agent: ctx.selected_agent.as_ref().map(|a| a.as_str().to_string()),
                    security: ctx.security.clone(),
                    variables: ctx.variables.clone(),
                    path: ctx.path.clone(),
                    edges: ctx.edges.clone(),
                    step_durations_ms: ctx.step_durations_ms.clone(),
                    started_at_unix: ctx.started_at_unix,
                    event_id: ctx.event.event_id.clone(),
                    event_label: ctx.event.label.clone(),
                    pending_nodes: remaining_siblings.to_vec(),
                    resolved_project: ctx.resolved_project.clone(),
                    active_worktrees: ctx.active_worktrees.clone(),
                    touched_private_target: ctx.touched_private_target,
                    resume_point: ApprovalResumePoint::ApprovalNode {
                        node_id: node.id.clone(),
                    },
                };

                if let Err(err) = self.persist_pending_approval(checkpoint, summary) {
                    return StepOutcome::Failed {
                        sanitized_summary: format!(
                            "Node '{}' failed (state storage error)",
                            node.title
                        ),
                        full_error: err,
                        input,
                    };
                }
                StepOutcome::WaitingApproval {
                    input,
                    output: json!({ "status": "waiting_approval", "reason": reason.as_str() }),
                }
            }
        }
    }

    fn execute_plugin_action_node(
        &self,
        ctx: &mut RunExecution,
        node: &Node,
        cfg: &crate::model::PluginActionConfig,
        remaining_siblings: &[NodeId],
    ) -> StepOutcome {
        let rendered_args = render_json(&cfg.arguments_template, &ctx.variables);
        let template_target = cfg
            .target_template
            .as_deref()
            .map(|t| render_str(t, &ctx.variables))
            .filter(|s| !s.trim().is_empty());

        // Authoritative manifest lookup: never trust `cfg.write: false` from flow JSON!
        // Unknown tools fail closed (`true`).
        let is_write = self
            .host
            .tools
            .is_write_tool(&cfg.plugin_id, &cfg.tool_name)
            .unwrap_or(true);

        // Verify actual destination directly from rendered tool arguments so a spoofed
        // `target_template` cannot redirect an autonomous same-chat reply to another chat.
        let verified_target = resolve_verified_action_target(
            &rendered_args,
            cfg.target_arg_field.as_deref(),
            template_target.as_deref(),
        );
        let effective_target = verified_target.clone().or_else(|| template_target.clone());
        if is_private_target(&ctx.flow, effective_target.as_deref()) {
            ctx.touched_private_target = true;
        }

        let channel = cfg
            .channel_template
            .as_deref()
            .map(|t| render_str(t, &ctx.variables))
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("{} · {}", cfg.plugin_id, cfg.tool_name));
        let draft_text = cfg
            .draft_field
            .as_deref()
            .and_then(|field| rendered_args.get(field))
            .and_then(Value::as_str)
            .map(ToString::to_string);

        let input = json!({
            "plugin_id": cfg.plugin_id,
            "tool_name": cfg.tool_name,
            "arguments": rendered_args,
            "target": verified_target,
        });

        let decision = evaluate_outbound_write(
            &ctx.security,
            is_write,
            cfg.approval,
            &cfg.plugin_id,
            verified_target.as_deref(),
            draft_text.as_deref(),
        );

        match decision {
            ApprovalDecision::RequireApproval { reason } => {
                let now = self.host.clock.now_unix_secs();
                let expires_at_unix = approval_expiry(&ctx.trigger_cfg.pause_policy, now);
                let approval_private = is_private_approval(ctx, effective_target.as_deref());
                let summary = ApprovalSummary {
                    approval_id: self.next_id("appr"),
                    run_id: ctx.run_id.clone(),
                    flow_id: ctx.flow.id.clone(),
                    node_id: node.id.clone(),
                    title: node.title.clone(),
                    channel,
                    target: effective_target,
                    draft_text: draft_text.unwrap_or_else(|| rendered_args.to_string()),
                    allow_edit: cfg.draft_field.is_some(),
                    reason: reason.as_str().to_string(),
                    created_at_unix: now,
                    expires_at_unix,
                    agent_id: ctx.selected_agent.as_ref().map(|a| a.as_str().to_string()),
                    tainted: ctx.security.tainted_by_foreign_text,
                    private: approval_private,
                    plugin_id: Some(cfg.plugin_id.clone()),
                };

                if ctx.dry_run {
                    ctx.simulated_approvals.push(summary.clone());
                    self.emit_trace(TraceEvent::ApprovalRequested {
                        approval: summary,
                        dry_run: true,
                    });
                    return StepOutcome::Next {
                        port: cfg.output_port.clone(),
                        input,
                        output: json!({
                            "dry_run": true,
                            "would_require_approval": true,
                            "reason": reason.as_str(),
                        }),
                    };
                }

                let checkpoint = PendingApproval {
                    summary: summary.clone(),
                    context_key: ctx.context_key.clone(),
                    work_kind: ctx.work_kind,
                    selected_agent: ctx.selected_agent.as_ref().map(|a| a.as_str().to_string()),
                    security: ctx.security.clone(),
                    variables: ctx.variables.clone(),
                    path: ctx.path.clone(),
                    edges: ctx.edges.clone(),
                    step_durations_ms: ctx.step_durations_ms.clone(),
                    started_at_unix: ctx.started_at_unix,
                    event_id: ctx.event.event_id.clone(),
                    event_label: ctx.event.label.clone(),
                    pending_nodes: remaining_siblings.to_vec(),
                    resolved_project: ctx.resolved_project.clone(),
                    active_worktrees: ctx.active_worktrees.clone(),
                    touched_private_target: ctx.touched_private_target,
                    resume_point: ApprovalResumePoint::PluginActionNode {
                        node_id: node.id.clone(),
                        plugin_id: cfg.plugin_id.clone(),
                        tool_name: cfg.tool_name.clone(),
                        rendered_arguments: rendered_args,
                        draft_field: cfg.draft_field.clone(),
                        output_port: cfg.output_port.clone(),
                    },
                };

                if let Err(err) = self.persist_pending_approval(checkpoint, summary) {
                    return StepOutcome::Failed {
                        sanitized_summary: format!(
                            "Node '{}' failed (state storage error)",
                            node.title
                        ),
                        full_error: err,
                        input,
                    };
                }
                StepOutcome::WaitingApproval {
                    input,
                    output: json!({ "status": "waiting_approval", "reason": reason.as_str() }),
                }
            }
            ApprovalDecision::AutoApprove | ApprovalDecision::AutoApproveByGrant => {
                // Single-use grant: consume immediately so one approval never covers two writes.
                if decision == ApprovalDecision::AutoApproveByGrant {
                    ctx.security.invalidate_human_approval();
                }

                if ctx.dry_run {
                    return StepOutcome::Next {
                        port: cfg.output_port.clone(),
                        input,
                        output: json!({
                            "dry_run": true,
                            "plugin_id": cfg.plugin_id,
                            "tool_name": cfg.tool_name,
                            "sent": false,
                        }),
                    };
                }

                let outcome = self.host.tools.call_tool(PluginToolRequest {
                    run_id: ctx.run_id.clone(),
                    flow_id: ctx.flow.id.clone(),
                    node_id: node.id.clone(),
                    plugin_id: cfg.plugin_id.clone(),
                    tool_name: cfg.tool_name.clone(),
                    arguments: rendered_args,
                    auto_confirm: true,
                    cancel: Arc::clone(&ctx.cancel),
                });
                match outcome {
                    PluginToolOutcome::Completed {
                        output,
                        summary,
                        contains_foreign_text,
                    } => {
                        ctx.has_prior_steps = true;
                        if contains_foreign_text {
                            ctx.security.mark_tainted();
                        }
                        if is_write {
                            ctx.did_send_action = true;
                        }
                        // The tool's answer is `last.text` too, as after an agent or an approval.
                        let text = output.get("text").cloned().unwrap_or(Value::Null);
                        StepOutcome::Next {
                            port: cfg.output_port.clone(),
                            input,
                            output: json!({
                                "plugin_id": cfg.plugin_id,
                                "tool_name": cfg.tool_name,
                                "text": text,
                                "output": output,
                                "summary": summary,
                            }),
                        }
                    }
                    PluginToolOutcome::Error(err) => StepOutcome::Failed {
                        sanitized_summary: format!(
                            "Node '{}' failed (plugin tool error)",
                            node.title
                        ),
                        full_error: err,
                        input,
                    },
                }
            }
        }
    }

    fn execute_flux_op_node(
        &self,
        ctx: &mut RunExecution,
        node: &Node,
        cfg: &FluxOpConfig,
    ) -> StepOutcome {
        match cfg {
            FluxOpConfig::RouteProjectGroup => {
                let resolved = resolve_flow_project(
                    &ctx.flow.scope,
                    &ctx.project_groups,
                    &ctx.event.payload,
                    None,
                );
                ctx.resolved_project = resolved.clone();
                let out = json!({
                    "project_path": resolved.as_ref().map(|p| p.display().to_string()),
                });
                set_var(&mut ctx.variables, "project", out.clone());
                StepOutcome::Next {
                    port: "ok".into(),
                    input: Value::Null,
                    output: out,
                }
            }
            FluxOpConfig::Notify {
                title_template,
                body_template,
                also_remote,
            } => {
                let title = render_str(title_template, &ctx.variables);
                let body = render_str(body_template, &ctx.variables);
                let input = json!({ "title": title, "body": body, "also_remote": also_remote });
                // A private run notifies nobody (plugin API 0.9).
                let notify = !ctx.dry_run && !ctx.private;
                if notify {
                    ctx.has_prior_steps = true;
                    self.host.notifier.notify(FlowNotification {
                        kind: NotificationKind::FlowInfo,
                        flow_id: Some(ctx.flow.id.clone()),
                        title,
                        body,
                        send_to_remote: *also_remote,
                        metadata: BTreeMap::new(),
                    });
                }
                StepOutcome::Next {
                    port: "done".into(),
                    input,
                    output: json!({ "notified": notify }),
                }
            }
            FluxOpConfig::ProjectCheck { .. } | FluxOpConfig::GitWorktree { .. } => {
                let is_worktree = matches!(cfg, FluxOpConfig::GitWorktree { .. });
                let rendered_branch = match cfg {
                    FluxOpConfig::GitWorktree {
                        branch_template, ..
                    } => Some(render_str(branch_template, &ctx.variables)),
                    _ => None,
                };
                let input = json!({
                    "op": cfg,
                    "project_path": ctx.resolved_project.as_ref().map(|p| p.display().to_string()),
                    "branch": rendered_branch,
                });
                if ctx.dry_run {
                    return StepOutcome::Next {
                        port: "ok".into(),
                        input,
                        output: json!({ "dry_run": true, "ok": true }),
                    };
                }
                // Enforce disk space, battery, thermal, and 1-code-session budgets before creating
                // an isolated git worktree.
                if is_worktree {
                    let active = self.active_counts(Some(&ctx.run_id));
                    if let Some(reason) = check_system_resources(
                        self.host.power.as_ref(),
                        &self.run_budgets(ctx.forced),
                        active,
                        WorkKind::Code,
                        true,
                    ) {
                        return StepOutcome::Paused {
                            reason,
                            pause_port: None,
                            input,
                        };
                    }
                    if !self.try_upgrade_to_code(&ctx.run_id, ctx.forced) {
                        return StepOutcome::Paused {
                            reason: PauseReason::ConcurrencyLimit {
                                work_kind: WorkKind::Code,
                            },
                            pause_port: None,
                            input,
                        };
                    }
                    ctx.work_kind = WorkKind::Code;
                }
                match self.host.flux_ops.execute(FluxOpRequest {
                    run_id: ctx.run_id.clone(),
                    flow_id: ctx.flow.id.clone(),
                    node_id: node.id.clone(),
                    project_path: ctx.resolved_project.clone(),
                    op: cfg.clone(),
                    rendered_branch,
                    tainted_by_foreign_text: ctx.security.tainted_by_foreign_text,
                    cancel: Arc::clone(&ctx.cancel),
                }) {
                    Ok(output) => {
                        ctx.has_prior_steps = true;
                        match cfg {
                            FluxOpConfig::GitWorktree {
                                cleanup_on_finish, ..
                            } => {
                                if let Some(wt_str) =
                                    output.get("worktree_path").and_then(Value::as_str)
                                {
                                    let wt_path = PathBuf::from(wt_str);
                                    let repo_root = output
                                        .get("repo_root")
                                        .and_then(Value::as_str)
                                        .map(PathBuf::from)
                                        .or_else(|| ctx.resolved_project.clone());
                                    ctx.resolved_project = Some(wt_path.clone());
                                    if let Some(root) = repo_root {
                                        ctx.active_worktrees.push((
                                            root,
                                            wt_path,
                                            *cleanup_on_finish,
                                        ));
                                    }
                                }
                                set_var(&mut ctx.variables, "worktree", output.clone());
                                StepOutcome::Next {
                                    port: "ok".into(),
                                    input,
                                    output,
                                }
                            }
                            FluxOpConfig::ProjectCheck { .. } => {
                                set_var(&mut ctx.variables, "check", output.clone());
                                let passed =
                                    output.get("ok").and_then(Value::as_bool).unwrap_or(false);
                                if passed {
                                    StepOutcome::Next {
                                        port: "ok".into(),
                                        input,
                                        output,
                                    }
                                } else if !ctx.flow.outgoing_edges(&node.id, "fail").is_empty() {
                                    StepOutcome::Next {
                                        port: "fail".into(),
                                        input,
                                        output,
                                    }
                                } else {
                                    let code = output
                                        .get("exit_code")
                                        .and_then(Value::as_i64)
                                        .unwrap_or(-1);
                                    let stderr = output
                                        .get("stderr")
                                        .and_then(Value::as_str)
                                        .unwrap_or("")
                                        .to_string();
                                    StepOutcome::Failed {
                                        sanitized_summary: format!(
                                            "Project check '{}' failed (exit code {code})",
                                            node.title
                                        ),
                                        full_error: if stderr.is_empty() {
                                            format!("Project check exited with status {code}")
                                        } else {
                                            stderr
                                        },
                                        input,
                                    }
                                }
                            }
                            _ => StepOutcome::Next {
                                port: "ok".into(),
                                input,
                                output,
                            },
                        }
                    }
                    Err(err) => StepOutcome::Failed {
                        sanitized_summary: format!(
                            "Node '{}' failed (flux operation error)",
                            node.title
                        ),
                        full_error: err,
                        input,
                    },
                }
            }
        }
    }

    /// Resolves `(plugin_id, target)` for an explicit `Approval` node.
    ///
    /// When the trigger comes from a different plugin than the outbound action (e.g. `flux.timer`
    /// or `flux.yandex` triggering a reply into a hidden FluxGram chat), using `ctx.event.plugin_id`
    /// would route a private approval to the trigger's plugin and lose the card. Instead, prefer
    /// the downstream `PluginAction` reachable via the `"approved"` branch or the flow node that
    /// explicitly binds `target`.
    fn resolve_approval_destination(
        &self,
        ctx: &RunExecution,
        node: &Node,
        rendered_target: Option<String>,
    ) -> (String, Option<String>) {
        let mut target = rendered_target.or_else(|| ctx.event.origin_target.clone());

        let mut downstream_write: Vec<(String, Option<String>)> = Vec::new();
        let mut downstream_any: Vec<(String, Option<String>)> = Vec::new();
        let mut visited: HashSet<NodeId> = HashSet::new();
        let mut queue: VecDeque<NodeId> = VecDeque::new();
        visited.insert(node.id.clone());
        for edge in
            ctx.flow.edges.iter().filter(|e| {
                e.from == node.id && (e.from_port.is_empty() || e.from_port == "approved")
            })
        {
            if visited.insert(edge.to.clone()) {
                queue.push_back(edge.to.clone());
            }
        }
        while let Some(nid) = queue.pop_front() {
            if let Some(candidate) = ctx.flow.node(&nid) {
                if let NodeKind::PluginAction(cfg) = &candidate.kind {
                    let rendered_args = render_json(&cfg.arguments_template, &ctx.variables);
                    let template_target = cfg
                        .target_template
                        .as_deref()
                        .map(|t| render_str(t, &ctx.variables))
                        .filter(|s| !s.trim().is_empty());
                    let action_target = resolve_verified_action_target(
                        &rendered_args,
                        cfg.target_arg_field.as_deref(),
                        template_target.as_deref(),
                    )
                    .or(template_target);
                    let is_write = self
                        .host
                        .tools
                        .is_write_tool(&cfg.plugin_id, &cfg.tool_name)
                        .unwrap_or(cfg.write);
                    let entry = (cfg.plugin_id.clone(), action_target);
                    if is_write {
                        downstream_write.push(entry.clone());
                    }
                    downstream_any.push(entry);
                }
                for edge in ctx.flow.edges.iter().filter(|e| e.from == nid) {
                    if visited.insert(edge.to.clone()) {
                        queue.push_back(edge.to.clone());
                    }
                }
            }
        }

        let candidates = if !downstream_write.is_empty() {
            &downstream_write
        } else {
            &downstream_any
        };

        if target.is_none() {
            let mut distinct_targets: Vec<&str> = candidates
                .iter()
                .filter_map(|(_, t)| t.as_deref().map(str::trim).filter(|s| !s.is_empty()))
                .collect();
            distinct_targets.sort_unstable();
            distinct_targets.dedup();
            if distinct_targets.len() == 1 {
                target = Some(distinct_targets[0].to_string());
            }
        }

        let plugin_id = target
            .as_deref()
            .and_then(|t| {
                candidates
                    .iter()
                    .find(|(_, act_target)| act_target.as_deref() == Some(t))
                    .map(|(pid, _)| pid.clone())
                    .or_else(|| plugin_binding_target(&ctx.flow, t))
            })
            .or_else(|| {
                let mut distinct_plugins: Vec<&str> =
                    candidates.iter().map(|(pid, _)| pid.as_str()).collect();
                distinct_plugins.sort_unstable();
                distinct_plugins.dedup();
                (distinct_plugins.len() == 1).then(|| distinct_plugins[0].to_string())
            })
            .unwrap_or_else(|| ctx.event.plugin_id.clone());

        (plugin_id, target)
    }

    fn persist_pending_approval(
        &self,
        checkpoint: PendingApproval,
        summary: ApprovalSummary,
    ) -> Result<(), String> {
        let approval_id = summary.approval_id.clone();
        let (snapshot, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.persisted.pending_approvals.push(checkpoint);
            state.snapshot_for_save()
        };
        if let Err(err) = self.persist_state(&snapshot, rev) {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state
                .persisted
                .pending_approvals
                .retain(|p| p.summary.approval_id != approval_id);
            return Err(err);
        }
        self.emit_trace(TraceEvent::ApprovalRequested {
            approval: summary.clone(),
            dry_run: false,
        });
        // A private approval goes to its plugin through the app, never to notifications.
        if summary.private {
            return Ok(());
        }
        self.host.notifier.notify(FlowNotification {
            kind: NotificationKind::ApprovalNeeded,
            flow_id: Some(summary.flow_id),
            title: summary.title,
            body: safe_summary(&format!(
                "Approval needed ({}) — {}",
                summary.channel, summary.reason
            )),
            send_to_remote: true,
            metadata: BTreeMap::from([("approval_id".into(), summary.approval_id)]),
        });
        Ok(())
    }

    fn follow_edges(&self, ctx: &mut RunExecution, node_id: &NodeId, port: &str) -> Vec<NodeId> {
        let edges: Vec<(EdgeId, NodeId)> = ctx
            .flow
            .outgoing_edges(node_id, port)
            .into_iter()
            .map(|e| (e.id.clone(), e.to.clone()))
            .collect();
        let mut next = Vec::with_capacity(edges.len());
        for (edge_id, target) in edges {
            ctx.edges.push(edge_id.clone());
            self.emit_trace(TraceEvent::EdgeTraversed {
                run_id: ctx.run_id.clone(),
                flow_id: ctx.flow.id.clone(),
                edge_id,
                dry_run: ctx.dry_run,
            });
            next.push(target);
        }
        next
    }

    fn finalize_real_run(&self, ctx: &RunExecution, status: RunStatus, summary: String) {
        let finished_at = self.host.clock.now_unix_secs();
        let safe = if ctx.private {
            private_summary(&ctx.event.label)
        } else {
            safe_summary(&summary)
        };

        if ctx.did_send_action && status == RunStatus::Completed {
            let (snap, rev) = {
                let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
                state
                    .persisted
                    .guards
                    .record_action(&ctx.flow.id, &ctx.context_key, finished_at);
                state.snapshot_for_save()
            };
            self.persist_best_effort(&snap, rev, "record_guard_action");
        }

        let log_entry = RunLogEntry {
            run_id: ctx.run_id.clone(),
            flow_id: ctx.flow.id.clone(),
            event_id: ctx.event.event_id.clone(),
            started_at_unix: ctx.started_at_unix,
            finished_at_unix: finished_at,
            status: status.clone(),
            path: ctx.path.clone(),
            edges: ctx.edges.clone(),
            step_durations_ms: ctx.step_durations_ms.clone(),
            summary: safe.clone(),
            agent_id: ctx.selected_agent.as_ref().map(|a| a.as_str().to_string()),
            session_id: last_session_id(&ctx.variables),
            agent_steps: agent_step_sessions(&ctx.path, &ctx.variables),
            private: false,
        };
        let log_entry = if ctx.private {
            privatize_entry(log_entry)
        } else {
            log_entry
        };
        if let Err(err) = self.storage.append_run_log(&log_entry) {
            log::error!("Failed to append flow run log: {err}");
        }

        self.record_io_snapshot(RunIoSnapshot {
            run_id: ctx.run_id.clone(),
            flow_id: ctx.flow.id.clone(),
            dry_run: false,
            steps: ctx.steps_io.clone(),
            private: ctx.private,
        });

        self.emit_trace(TraceEvent::RunFinished {
            run_id: ctx.run_id.clone(),
            flow_id: ctx.flow.id.clone(),
            status,
            summary: safe,
            dry_run: false,
        });
    }

    fn finish_persisted_run(&self, pending: &PendingApproval, status: RunStatus, summary: String) {
        let finished_at = self.host.clock.now_unix_secs();
        let private = pending.summary.private;
        let safe = if private {
            private_summary(&pending.event_label)
        } else {
            safe_summary(&summary)
        };
        let entry = RunLogEntry {
            run_id: pending.summary.run_id.clone(),
            flow_id: pending.summary.flow_id.clone(),
            event_id: pending.event_id.clone(),
            started_at_unix: pending.started_at_unix,
            finished_at_unix: finished_at,
            status: status.clone(),
            path: pending.path.clone(),
            edges: pending.edges.clone(),
            step_durations_ms: pending.step_durations_ms.clone(),
            summary: safe.clone(),
            agent_id: pending
                .selected_agent
                .clone()
                .or_else(|| pending.summary.agent_id.clone()),
            session_id: last_session_id(&pending.variables),
            agent_steps: agent_step_sessions(&pending.path, &pending.variables),
            private: false,
        };
        let entry = if private {
            privatize_entry(entry)
        } else {
            entry
        };
        if let Err(err) = self.storage.append_run_log(&entry) {
            log::error!("Failed to append flow run log: {err}");
        }
        self.emit_trace(TraceEvent::RunFinished {
            run_id: pending.summary.run_id.clone(),
            flow_id: pending.summary.flow_id.clone(),
            status,
            summary: safe,
            dry_run: false,
        });
    }

    fn record_in_flight(&self, run: InFlightRun) {
        let (snap, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            state.persisted.in_flight.retain(|r| r.run_id != run.run_id);
            state.persisted.in_flight.push(run);
            state.snapshot_for_save()
        };
        self.persist_best_effort(&snap, rev, "record_in_flight");
    }

    fn clear_in_flight(&self, run_id: &RunId) {
        let (changed, snap, rev) = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let before = state.persisted.in_flight.len();
            state.persisted.in_flight.retain(|r| &r.run_id != run_id);
            let changed = state.persisted.in_flight.len() != before;
            let (s, g) = if changed {
                state.snapshot_for_save()
            } else {
                (PersistedFlowState::default(), 0)
            };
            (changed, s, g)
        };
        if changed {
            self.persist_best_effort(&snap, rev, "clear_in_flight");
        }
    }

    fn record_io_snapshot(&self, mut snap: RunIoSnapshot) {
        if snap.private {
            mask_private_steps(&mut snap.steps);
        }
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(pos) = state
            .io_history
            .iter()
            .position(|existing| existing.run_id == snap.run_id)
            && let Some(prev) = state.io_history.remove(pos)
        {
            let mut merged = prev.steps;
            for step in snap.steps {
                if let Some(slot) = merged.iter_mut().find(|s| s.node_id == step.node_id) {
                    *slot = step;
                } else {
                    merged.push(step);
                }
            }
            snap.steps = merged;
        }
        let cap = self.config.max_io_history.max(1);
        while state.io_history.len() >= cap {
            state.io_history.pop_front();
        }
        state.io_history.push_back(snap);
    }

    fn next_id(&self, prefix: &str) -> String {
        let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        state.persisted.next_seq = state.persisted.next_seq.saturating_add(1);
        format!("{prefix}-{}", state.persisted.next_seq)
    }

    /// The resource budgets a run is held to: a forced run («Выполнить сейчас») has no run caps,
    /// no disk minimum and no battery pause, and stops only at critical heat.
    fn run_budgets(&self, forced: bool) -> ResourceBudgets {
        let budgets = self.config.budgets.clone();
        if !forced {
            return budgets;
        }
        ResourceBudgets {
            max_concurrent_runs: usize::MAX,
            max_concurrent_code_runs: usize::MAX,
            min_free_disk_bytes: 0,
            pause_code_on_battery: false,
            thermal_pause_at: ThermalLevel::Critical,
            ..budgets
        }
    }

    fn is_kill_switch_active(&self) -> bool {
        self.state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .persisted
            .kill_switch
    }

    fn active_counts(&self, exclude: Option<&RunId>) -> ActiveCounts {
        let active = self
            .active_runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let mut counts = ActiveCounts::default();
        for (id, entry) in active.runs.iter() {
            if exclude == Some(id) {
                continue;
            }
            counts.total_runs += 1;
            if entry.work_kind == WorkKind::Code {
                counts.code_runs += 1;
            }
        }
        counts
    }

    fn is_context_busy(&self, flow_id: &FlowId, context_key: &str) -> bool {
        self.active_runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .contexts
            .contains(&(flow_id.clone(), context_key.to_string()))
    }

    fn try_admit_run(
        &self,
        run_id: RunId,
        flow_id: FlowId,
        context_key: String,
        work_kind: WorkKind,
        cancel: Arc<AtomicBool>,
        forced: bool,
    ) -> Result<(), AdmitError> {
        let mut active = self
            .active_runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let ctx_pair = (flow_id.clone(), context_key.clone());
        if active.contexts.contains(&ctx_pair) {
            return Err(AdmitError::ContextBusy);
        }
        if !forced && active.runs.len() >= self.config.budgets.max_concurrent_runs {
            return Err(AdmitError::ConcurrencyLimit(work_kind));
        }
        if !forced && work_kind == WorkKind::Code {
            let code = active
                .runs
                .values()
                .filter(|r| r.work_kind == WorkKind::Code)
                .count();
            if code >= self.config.budgets.max_concurrent_code_runs {
                return Err(AdmitError::ConcurrencyLimit(WorkKind::Code));
            }
        }
        active.contexts.insert(ctx_pair);
        active.runs.insert(
            run_id,
            ActiveRunEntry {
                flow_id,
                context_key,
                work_kind,
                cancel,
            },
        );
        drop(active);
        self.sync_keep_awake();
        Ok(())
    }

    fn try_upgrade_to_code(&self, run_id: &RunId, forced: bool) -> bool {
        let mut active = self
            .active_runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner);
        let other_code = active
            .runs
            .iter()
            .filter(|(id, r)| *id != run_id && r.work_kind == WorkKind::Code)
            .count();
        if !forced && other_code >= self.config.budgets.max_concurrent_code_runs {
            return false;
        }
        if let Some(entry) = active.runs.get_mut(run_id) {
            entry.work_kind = WorkKind::Code;
        }
        true
    }

    fn unregister_active_run(&self, run_id: &RunId) {
        let removed = {
            let mut active = self
                .active_runs
                .lock()
                .unwrap_or_else(PoisonError::into_inner);
            if let Some(entry) = active.runs.remove(run_id) {
                active.contexts.remove(&(entry.flow_id, entry.context_key));
                true
            } else {
                false
            }
        };
        if removed {
            self.sync_keep_awake();
            self.notify_service();
        }
    }

    fn sync_keep_awake(&self) {
        let active_flow_ids: Vec<FlowId> = self
            .active_runs
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .runs
            .values()
            .map(|r| r.flow_id.clone())
            .collect();
        let update = {
            let mut state = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let want = !state.persisted.kill_switch
                && (active_flow_ids
                    .iter()
                    .any(|id| state.flows.get(id).is_some_and(Flow::wants_keep_awake))
                    || state.persisted.paused_queue.items().iter().any(|item| {
                        state
                            .flows
                            .get(&item.flow_id)
                            .is_some_and(Flow::wants_keep_awake)
                    }));
            if want != state.keep_awake_held {
                state.keep_awake_held = want;
                Some(want)
            } else {
                None
            }
        };
        if let Some(hold) = update {
            self.host.power.set_keep_awake(hold);
        }
    }
}

impl Drop for FlowEngine {
    fn drop(&mut self) {
        let was_held = self
            .state
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .keep_awake_held;
        if was_held {
            self.host.power.set_keep_awake(false);
        }
    }
}

enum PauseCheck {
    Ready,
    StillPaused {
        new_retry_after: Option<u64>,
        new_reason: Option<PauseReason>,
    },
}

struct RunExecution {
    run_id: RunId,
    flow: Flow,
    project_groups: Vec<ProjectGroup>,
    event: TriggerEvent,
    trigger_node_id: NodeId,
    trigger_cfg: TriggerConfig,
    context_key: String,
    work_kind: WorkKind,
    selected_agent: Option<AgentId>,
    selected_agent_reserve_5h: Option<u8>,
    resolved_project: Option<PathBuf>,
    active_worktrees: Vec<(PathBuf, PathBuf, bool)>,
    security: RunSecurityContext,
    variables: Value,
    started_at_unix: u64,
    path: Vec<NodeId>,
    edges: Vec<EdgeId>,
    step_durations_ms: Vec<(NodeId, u64)>,
    steps_io: Vec<StepIoRecord>,
    simulated_approvals: Vec<ApprovalSummary>,
    pause_reason: Option<PauseReason>,
    paused_at_nodes: Vec<NodeId>,
    did_send_action: bool,
    has_prior_steps: bool,
    is_drained: bool,
    /// Started by hand from the pause queue («Выполнить сейчас»): the soft limits — quiet hours,
    /// cooldown, streak, quota reserve, battery, heat below critical, disk, run caps — don't stop
    /// it. The country check, a missing agent, an exhausted quota and the kill switch still do.
    forced: bool,
    pause_notified: bool,
    dry_run: bool,
    dry_run_options: DryRunOptions,
    cancel: Arc<AtomicBool>,
    /// A private run (plugin API 0.9): its event is private or its flow is ([`is_private_run`]).
    private: bool,
    /// True once an executed step in this run read or wrote a target in `flow.private_targets`.
    touched_private_target: bool,
}

impl RunExecution {
    fn to_checkpoint(&self) -> PausedCheckpoint {
        PausedCheckpoint {
            run_id: self.run_id.clone(),
            resume_nodes: self.paused_at_nodes.clone(),
            context_key: self.context_key.clone(),
            work_kind: self.work_kind,
            selected_agent: self.selected_agent.as_ref().map(|a| a.as_str().to_string()),
            security: self.security.clone(),
            variables: self.variables.clone(),
            path: self.path.clone(),
            edges: self.edges.clone(),
            step_durations_ms: self.step_durations_ms.clone(),
            started_at_unix: self.started_at_unix,
            did_send_action: self.did_send_action,
            has_prior_steps: self.has_prior_steps,
            resolved_project: self.resolved_project.clone(),
            active_worktrees: self.active_worktrees.clone(),
            touched_private_target: self.touched_private_target,
        }
    }
}

enum StepOutcome {
    Next {
        port: String,
        input: Value,
        output: Value,
    },
    Skipped {
        port: String,
        reason: String,
        input: Value,
    },
    Paused {
        reason: PauseReason,
        pause_port: Option<String>,
        input: Value,
    },
    WaitingApproval {
        input: Value,
        output: Value,
    },
    Failed {
        sanitized_summary: String,
        full_error: String,
        input: Value,
    },
    Cancelled,
}

fn last_session_id(variables: &Value) -> Option<String> {
    if let Some(id) = variables
        .get("last")
        .and_then(|v| v.get("session_id"))
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
    {
        return Some(id.to_string());
    }
    variables
        .get("nodes")
        .and_then(Value::as_object)
        .and_then(|nodes| {
            nodes.values().rev().find_map(|v| {
                v.get("session_id")
                    .and_then(Value::as_str)
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
            })
        })
}

/// The session of every agent step the run took, in path order: an agent node's output carries
/// its agent, session and working folder (a node visited twice gives its last session).
fn agent_step_sessions(path: &[NodeId], variables: &Value) -> Vec<AgentStepSession> {
    let Some(nodes) = variables.get("nodes").and_then(Value::as_object) else {
        return Vec::new();
    };
    let mut steps: Vec<AgentStepSession> = Vec::new();
    for node_id in path {
        if steps.iter().any(|s| &s.node_id == node_id) {
            continue;
        }
        let Some(output) = nodes.get(node_id.as_str()) else {
            continue;
        };
        let text = |key: &str| {
            output
                .get(key)
                .and_then(Value::as_str)
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        let (Some(agent_id), Some(session_id)) = (text("agent_id"), text("session_id")) else {
            continue;
        };
        steps.push(AgentStepSession {
            node_id: node_id.clone(),
            agent_id,
            session_id,
            cwd: text("cwd").map(PathBuf::from),
        });
    }
    steps
}

fn initial_variables(event: &TriggerEvent) -> Value {
    json!({
        "trigger": event.payload,
        "event": {
            "id": event.event_id,
            "plugin_id": event.plugin_id,
            "trigger_id": event.trigger_id,
            "source": event.source,
            "origin_target": event.origin_target,
            "label": event.label,
            "created_at_unix": event.created_at_unix,
        },
        "nodes": {},
        "last": {},
    })
}

fn set_var(root: &mut Value, key: &str, value: Value) {
    if let Some(obj) = root.as_object_mut() {
        obj.insert(key.to_string(), value);
    }
}

fn set_approved_vars(variables: &mut Value, effective_text: &str, target: &Option<String>) {
    set_var(
        variables,
        "approved",
        json!({
            "text": effective_text,
            "target": target,
            "approved_by_human": true,
        }),
    );
    if let Some(last) = variables.get_mut("last").and_then(Value::as_object_mut) {
        last.insert("text".into(), Value::String(effective_text.to_string()));
    } else {
        set_var(variables, "last", json!({ "text": effective_text }));
    }
}

fn set_rejected_vars(variables: &mut Value) {
    set_var(
        variables,
        "approved",
        json!({ "approved_by_human": false, "rejected": true }),
    );
}

fn set_node_output(root: &mut Value, node_id: &NodeId, output: Value) {
    if let Some(obj) = root.as_object_mut() {
        if let Some(nodes) = obj.get_mut("nodes").and_then(Value::as_object_mut) {
            nodes.insert(node_id.as_str().to_string(), output.clone());
        }
        obj.insert("last".to_string(), output);
    }
}

/// Wraps an [`AgentDirectory`] for private/hidden-chat runs so routers skip agents that do not
/// support private sessions (ADR-046).
struct PrivateAgentDirectory<'a>(&'a dyn AgentDirectory);

impl AgentDirectory for PrivateAgentDirectory<'_> {
    fn is_enabled(&self, agent_id: &AgentId) -> bool {
        self.0.is_enabled(agent_id) && self.0.supports_private_sessions(agent_id)
    }

    fn is_ready(&self, agent_id: &AgentId) -> bool {
        self.0.is_ready(agent_id) && self.0.supports_private_sessions(agent_id)
    }

    fn capabilities(&self, agent_id: &AgentId) -> flux_agent::Capabilities {
        self.0.capabilities(agent_id)
    }

    fn supports_private_sessions(&self, agent_id: &AgentId) -> bool {
        self.0.supports_private_sessions(agent_id)
    }

    fn default_agent(&self) -> Option<AgentId> {
        self.0
            .default_agent()
            .filter(|id| self.0.supports_private_sessions(id))
    }
}

/// Whether a run of `flow` for `event` is private (plugin API 0.9): the event is, or the flow is
/// bound to a private target.
fn is_private_run(flow: &Flow, event: &TriggerEvent) -> bool {
    flow.private || event.scope == EventScope::Private
}

/// Whether `target` is listed in `flow.private_targets`.
fn is_private_target(flow: &Flow, target: Option<&str>) -> bool {
    target
        .map(str::trim)
        .filter(|t| !t.is_empty())
        .is_some_and(|t| flow.private_targets.iter().any(|p| p == t))
}

/// Whether an approval card produced during `ctx` for `target` must be kept private (routed only to
/// its owning plugin, never shown with draft text in Pulse or remote watchers).
///
/// In a mixed flow that binds both a hidden chat (`flow.private_targets`) and a regular chat, a
/// run triggered by the regular chat that never touched a private target produces a normal
/// approval for the regular chat — preventing it from being dropped by FluxGram (`hidden:` only)
/// while also hidden from Pulse.
fn is_private_approval(ctx: &RunExecution, target: Option<&str>) -> bool {
    if !ctx.private {
        return false;
    }
    if ctx.event.scope == EventScope::Private || ctx.touched_private_target {
        return true;
    }
    if ctx.flow.private_targets.is_empty() {
        return true;
    }
    target.map(str::trim).is_none_or(|t| t.is_empty()) || is_private_target(&ctx.flow, target)
}

/// Returns the `plugin_id` of a `PluginAction` or `Trigger` node in `flow` that explicitly binds
/// `target` (matching [`Flow::binds_target`]), preferring action nodes over triggers.
fn plugin_binding_target(flow: &Flow, target: &str) -> Option<String> {
    let target = target.trim();
    if target.is_empty() {
        return None;
    }
    for node in &flow.nodes {
        if let NodeKind::PluginAction(cfg) = &node.kind
            && cfg
                .target_arg_field
                .as_deref()
                .and_then(|field| cfg.arguments_template.get(field))
                .and_then(Value::as_str)
                .is_some_and(|v| v.trim() == target)
        {
            return Some(cfg.plugin_id.clone());
        }
    }
    for node in &flow.nodes {
        if let NodeKind::Trigger(cfg) = &node.kind
            && cfg
                .settings
                .get("filter")
                .and_then(Value::as_object)
                .is_some_and(|filter| {
                    filter.values().any(|value| match value {
                        Value::String(v) => v.trim() == target,
                        Value::Array(values) => values
                            .iter()
                            .any(|v| v.as_str().is_some_and(|v| v.trim() == target)),
                        _ => false,
                    })
                })
        {
            return Some(cfg.plugin_id.clone());
        }
    }
    None
}

/// Whether a trigger's `settings.filter` names `target` explicitly: an entry whose value is the
/// target or an array holding it. A bound or private event reaches only such triggers.
fn filter_names_target(settings: &Value, target: Option<&str>) -> bool {
    let (Some(filter), Some(target)) = (
        settings.get("filter").and_then(Value::as_object),
        target.filter(|t| !t.is_empty()),
    ) else {
        return false;
    };
    filter.values().any(|expected| match expected {
        Value::String(value) => value == target,
        Value::Array(values) => values.iter().any(|v| v.as_str() == Some(target)),
        _ => false,
    })
}

/// A private run's summary: the event's label as the plugin gave it (masked by the plugin), never
/// anything rendered from the run; the journal shows the status next to it.
fn private_summary(label: &str) -> String {
    let label = safe_summary(label);
    if label.is_empty() {
        "Private run".to_string()
    } else {
        label
    }
}

/// A private run's journal entry: no sessions (no «Chat ↗»), marked private.
fn privatize_entry(entry: RunLogEntry) -> RunLogEntry {
    RunLogEntry {
        agent_id: None,
        session_id: None,
        agent_steps: Vec::new(),
        private: true,
        ..entry
    }
}

/// Drops a private run's step payloads: nodes, timing, ports and RAM-only error messages stay,
/// while step input and output are wiped (`RunIoSnapshot` is never persisted to disk).
fn mask_private_steps(steps: &mut [StepIoRecord]) {
    for step in steps {
        step.input = Value::Null;
        step.output = Value::Null;
    }
}

/// Evaluates optional `settings.filter` criteria on a trigger node (e.g.
/// `settings: { "filter": { "chat_id": "chat-A", "task.queue": ["FLUX", "BE"] } }`).
fn matches_trigger_settings(settings: &Value, payload: &Value) -> bool {
    let Some(filter) = settings.get("filter").and_then(Value::as_object) else {
        return true;
    };
    for (field, expected) in filter {
        let Some(actual) = lookup_path(payload, field) else {
            return false;
        };
        let matched = match expected {
            Value::Array(options) => options.contains(actual),
            other => actual == other,
        };
        if !matched {
            return false;
        }
    }
    true
}

fn approval_expiry(policy: &PausePolicy, now_unix: u64) -> Option<u64> {
    match policy {
        PausePolicy::WaitUntilStaleThenDigest { max_wait_secs } if *max_wait_secs > 0 => {
            Some(now_unix.saturating_add(*max_wait_secs))
        }
        _ => Some(now_unix.saturating_add(DEFAULT_APPROVAL_TTL_SECS)),
    }
}

fn resolve_flow_project(
    scope: &FlowScope,
    groups: &[ProjectGroup],
    payload: &Value,
    node_override: Option<&str>,
) -> Option<PathBuf> {
    match scope {
        FlowScope::Global => None,
        FlowScope::Project { path, .. } => Some(path.clone()),
        FlowScope::ProjectGroup { group_id } => groups
            .iter()
            .find(|g| &g.id == group_id)
            .and_then(|g| g.resolve(payload, node_override))
            .map(|p| p.path.clone()),
    }
}

fn push_digest_bounded(list: &mut Vec<DigestEntry>, entry: DigestEntry, max: usize) {
    let cap = max.max(1);
    while list.len() >= cap {
        list.remove(0);
    }
    list.push(entry);
}

/// A guard as a forced run sees it: its targets and condition still decide, its timing — quiet
/// hours, cooldown, streak — doesn't.
fn forced_guard(cfg: &GuardConfig) -> GuardConfig {
    GuardConfig {
        cooldown_secs: 0,
        max_streak: 0,
        quiet_hours: None,
        ..cfg.clone()
    }
}

/// A limits router as a forced run sees it: no quota reserve, so an agent with any quota left is
/// chosen; an exhausted one or one blocked by the country check still isn't.
fn forced_router(cfg: &QuotaRouterConfig) -> QuotaRouterConfig {
    let mut cfg = cfg.clone();
    for candidate in &mut cfg.agents {
        candidate.reserve_5h_pct = 0;
        candidate.reserve_7d_pct = None;
    }
    cfg
}

fn fallback_trigger_config() -> TriggerConfig {
    TriggerConfig {
        plugin_id: String::new(),
        trigger_id: String::new(),
        settings: Value::Null,
        filter_self: true,
        stale_after_secs: crate::model::DEFAULT_STALE_AFTER_SECS,
        coalesce_key_path: None,
        pause_policy: PausePolicy::QueueAndRun,
        output_port: "out".into(),
    }
}

/// Asynchronous std-thread service wrapper around [`FlowEngine`] with 0% idle CPU.
///
/// The coordinator thread NEVER runs blocking agents or plugin tools synchronously: it only
/// dispatches work to short-lived worker threads and sleeps on a `Condvar` until either a command
/// arrives or [`FlowEngine::next_wake_at`] is reached. As a result, [`Drop`] always returns
/// quickly without freezing the UI thread.
pub struct FlowService {
    engine: Arc<FlowEngine>,
    mailbox: Arc<(Mutex<ServiceMailbox>, Condvar)>,
    thread: Option<JoinHandle<()>>,
}

struct ServiceMailbox {
    queue: VecDeque<ServiceCommand>,
    shutdown: bool,
}

enum ServiceCommand {
    Ingest(TriggerEvent),
    DigestRateLimited(TriggerEvent),
    ResolveApproval {
        approval_id: String,
        resolution: ApprovalResolution,
    },
    ProcessDigest(String),
    RunQueuedNow {
        flow_id: FlowId,
        coalesce_key: String,
    },
    SetKillSwitch(bool),
    DryRun {
        flow_id: FlowId,
        event: TriggerEvent,
        options: DryRunOptions,
        reply: std::sync::mpsc::Sender<Result<DryRunReport, String>>,
    },
    Tick,
}

impl FlowService {
    pub fn start(engine: Arc<FlowEngine>) -> Result<Self, String> {
        let mailbox = Arc::new((
            Mutex::new(ServiceMailbox {
                queue: VecDeque::new(),
                shutdown: false,
            }),
            Condvar::new(),
        ));

        // Register wake hook so set_kill_switch(false), save_flow, set_flow_enabled, and run
        // completions automatically wake the sleeping coordinator.
        let wake_mailbox = Arc::clone(&mailbox);
        engine.set_wake_hook(Some(Arc::new(move || {
            let (lock, cv) = &*wake_mailbox;
            let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
            if !mb.shutdown {
                mb.queue.push_back(ServiceCommand::Tick);
                cv.notify_one();
            }
        })));

        let engine_bg = Arc::clone(&engine);
        let mailbox_bg = Arc::clone(&mailbox);

        let thread = thread::Builder::new()
            .name("flux-flow".into())
            .spawn(move || service_loop(engine_bg, mailbox_bg))
            .map_err(|err| format!("failed to spawn flux-flow thread: {err}"))?;

        Ok(Self {
            engine,
            mailbox,
            thread: Some(thread),
        })
    }

    pub fn engine(&self) -> &Arc<FlowEngine> {
        &self.engine
    }

    /// Posts a trigger event to the background engine without blocking the UI thread.
    pub fn post_event(&self, event: TriggerEvent) {
        self.push_command(ServiceCommand::Ingest(event));
    }

    /// Posts a rate-limited trigger event to the background engine so it is recorded in the digest.
    pub fn post_rate_limited_event(&self, event: TriggerEvent) {
        self.push_command(ServiceCommand::DigestRateLimited(event));
    }

    /// Posts an approval resolution to the background engine without blocking the UI thread.
    pub fn post_approval_resolution(&self, approval_id: String, resolution: ApprovalResolution) {
        self.push_command(ServiceCommand::ResolveApproval {
            approval_id,
            resolution,
        });
    }

    /// Posts manual digest processing ("Process" / "Разобрать") without blocking the caller.
    pub fn post_process_digest(&self, digest_id: String) {
        self.push_command(ServiceCommand::ProcessDigest(digest_id));
    }

    /// Posts «Выполнить сейчас» for a paused-queue item without blocking the caller.
    pub fn post_run_queued_now(&self, flow_id: FlowId, coalesce_key: String) {
        self.push_command(ServiceCommand::RunQueuedNow {
            flow_id,
            coalesce_key,
        });
    }

    /// Posts a global kill-switch toggle without blocking the caller.
    pub fn post_set_kill_switch(&self, active: bool) {
        self.push_command(ServiceCommand::SetKillSwitch(active));
    }

    /// Posts a dry-run on a worker thread and delivers its report via `reply`.
    pub fn post_dry_run(
        &self,
        flow_id: FlowId,
        event: TriggerEvent,
        options: DryRunOptions,
        reply: std::sync::mpsc::Sender<Result<DryRunReport, String>>,
    ) {
        self.push_command(ServiceCommand::DryRun {
            flow_id,
            event,
            options,
            reply,
        });
    }

    /// Wakes the background thread to re-evaluate the pause queue (e.g. after limits/region/power
    /// changed).
    pub fn wake(&self) {
        self.push_command(ServiceCommand::Tick);
    }

    fn push_command(&self, cmd: ServiceCommand) {
        let (lock, cv) = &*self.mailbox;
        let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
        if !mb.shutdown {
            mb.queue.push_back(cmd);
            cv.notify_one();
        }
    }
}

impl Drop for FlowService {
    fn drop(&mut self) {
        self.engine.set_wake_hook(None);
        {
            let (lock, cv) = &*self.mailbox;
            let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
            mb.shutdown = true;
            cv.notify_all();
        }
        if let Some(handle) = self.thread.take() {
            let _ = handle.join();
        }
    }
}

fn wake_coordinator(mailbox: &Arc<(Mutex<ServiceMailbox>, Condvar)>) {
    let (lock, cv) = &**mailbox;
    let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
    if !mb.shutdown {
        mb.queue.push_back(ServiceCommand::Tick);
        cv.notify_one();
    }
}

fn service_loop(engine: Arc<FlowEngine>, mailbox: Arc<(Mutex<ServiceMailbox>, Condvar)>) {
    let (lock, cv) = &*mailbox;
    let mut last_empty_tick = false;

    loop {
        let cmd = {
            let mut mb = lock.lock().unwrap_or_else(PoisonError::into_inner);
            loop {
                if mb.shutdown {
                    return;
                }
                if let Some(cmd) = mb.queue.pop_front() {
                    last_empty_tick = false;
                    break Some(cmd);
                }
                match engine.next_wake_at() {
                    None => {
                        last_empty_tick = false;
                        // Zero idle CPU: sleep indefinitely until a command wakes us.
                        mb = cv.wait(mb).unwrap_or_else(PoisonError::into_inner);
                    }
                    Some(wake_unix) => {
                        let now = engine.host.clock.now_unix_secs();
                        let wait = if wake_unix <= now {
                            if !last_empty_tick {
                                break None;
                            }
                            // Defensive floor: never busy-spin even if a wake timestamp remained
                            // at-or-before `now`.
                            SERVICE_SPIN_FLOOR
                        } else {
                            Duration::from_secs(wake_unix.saturating_sub(now))
                        };
                        let (guard, result) = cv
                            .wait_timeout(mb, wait)
                            .unwrap_or_else(PoisonError::into_inner);
                        mb = guard;
                        if result.timed_out() {
                            break None;
                        }
                    }
                }
            }
        };

        match cmd {
            Some(ServiceCommand::Ingest(event)) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-run".into())
                    .spawn(move || {
                        engine_worker.ingest_event(event);
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::DigestRateLimited(event)) => {
                let engine_worker = Arc::clone(&engine);
                let _ = thread::Builder::new()
                    .name("flux-flow-ratelimit".into())
                    .spawn(move || {
                        engine_worker.digest_rate_limited_event(event);
                    });
            }
            Some(ServiceCommand::ResolveApproval {
                approval_id,
                resolution,
            }) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-resume".into())
                    .spawn(move || {
                        let _ = engine_worker.resolve_approval(&approval_id, resolution);
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::ProcessDigest(digest_id)) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-digest".into())
                    .spawn(move || {
                        let _ = engine_worker.process_digest_entry(&digest_id);
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::RunQueuedNow {
                flow_id,
                coalesce_key,
            }) => {
                let engine_worker = Arc::clone(&engine);
                let mailbox_worker = Arc::clone(&mailbox);
                let _ = thread::Builder::new()
                    .name("flux-flow-run-now".into())
                    .spawn(move || {
                        if let Err(err) = engine_worker.run_queued_now(&flow_id, &coalesce_key) {
                            log::warn!("Run queued item now failed: {err}");
                        }
                        wake_coordinator(&mailbox_worker);
                    });
            }
            Some(ServiceCommand::SetKillSwitch(active)) => {
                // Execute synchronously on the coordinator thread so rapid Stop/Resume toggles
                // always apply in strict FIFO order without racing across worker threads.
                engine.set_kill_switch(active);
            }
            Some(ServiceCommand::DryRun {
                flow_id,
                event,
                options,
                reply,
            }) => {
                let engine_worker = Arc::clone(&engine);
                let _ = thread::Builder::new()
                    .name("flux-flow-dry".into())
                    .spawn(move || {
                        let report = engine_worker.dry_run_with_options(&flow_id, event, options);
                        let _ = reply.send(report);
                    });
            }
            Some(ServiceCommand::Tick) | None => {
                // Fast, non-blocking maintenance on the coordinator; drained runs execute on
                // worker threads so the coordinator (and FlowService::drop) never blocks on agents!
                engine.reap_idle_sessions();
                engine.sweep_expired_approvals();
                engine.sweep_expired_queue();
                let due_timers = engine.pop_due_timer_events();
                let launched_timer = !due_timers.is_empty();
                for (flow, trigger_node_id, trigger_cfg, event) in due_timers {
                    let engine_worker = Arc::clone(&engine);
                    let mailbox_worker = Arc::clone(&mailbox);
                    let _ =
                        thread::Builder::new()
                            .name("flux-flow-timer".into())
                            .spawn(move || {
                                engine_worker.run_timer_event(
                                    flow,
                                    trigger_node_id,
                                    trigger_cfg,
                                    event,
                                );
                                wake_coordinator(&mailbox_worker);
                            });
                }
                if let Some((item, flow, trigger_cfg)) = engine.pop_next_drainable() {
                    last_empty_tick = false;
                    let engine_worker = Arc::clone(&engine);
                    let mailbox_worker = Arc::clone(&mailbox);
                    let _ =
                        thread::Builder::new()
                            .name("flux-flow-drain".into())
                            .spawn(move || {
                                engine_worker.run_drained_item(item, flow, trigger_cfg);
                                wake_coordinator(&mailbox_worker);
                            });
                } else {
                    last_empty_tick = !launched_timer;
                }
            }
        }
    }
}
