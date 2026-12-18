//! App-wide background automation service and GPUI model (`FlowsModel`, ADR-045 Part 2).
//!
//! Owns the single [`FlowService`] instance, pumps live [`TraceEvent`]s and [`HostUiCommand`]s on
//! the GPUI thread, mirrors host state (`ReadyAgents`, `LatestLimits`, `RegionGuard`, `Settings`,
//! plugin manifests) without blocking background threads, synchronizes active trigger subscriptions
//! to plugins, and handles API 0.8 `automation` plugin calls.
//!
//! API 0.9 (automations bound to chats): a flow's bindings are the grants of its plugin tool calls
//! ([`flow_grants`]); a private run's approvals never reach the Pulse or remote watchers — each is
//! delivered to its plugin ([`FlowsModel::sync_private_approvals`]); a private agent step runs in a
//! fresh session that saves nothing and is shut down after it; the plugins' targets for the
//! pickers are read with [`FlowsModel::plugin_targets`], their changes bump
//! [`FlowsModel::targets_gen`].

use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(feature = "scenario")]
use flux_agent::AgentId;
use flux_agent::{
    Activity, EntryKind, ImageAttachment, ModeRole, Notice, SessionStartOptions, Status, UserInput,
    find_mode_by_role,
};
use flux_flow::{
    AgentRunRequest, AgentRunResult, ApprovalMode, ApprovalResolution, ApprovalSummary,
    DigestReason, DryRunOptions, DryRunReport, EdgeId, EngineConfig, EngineSnapshot, EventScope,
    EventSource, Flow, FlowEngine, FlowId, FlowNotification, FlowService, FlowStorage,
    MediaAttachment, NodeId, NodeKind, NotificationKind as FlowNoticeKind, PauseReason,
    ProjectGroup, RegionVerdict, RunId, RunIoSnapshot, RunLogEntry, RunStatus, TraceEvent,
    TriggerEvent,
};
use flux_plugin::api::events::Event as PluginEvent;
use flux_plugin::automation::{
    self as plugin_auto, ApprovalAction, ApprovalItem, AutomationCall, AutomationEvent,
    AutomationReply, AutomationTarget, DigestItem, EmittedTrigger, EngineStatus, FlowInfo,
    FlowNotice, NoticeKind as PluginNoticeKind, TriggerSource, TriggerSub,
};
use flux_plugin::claude_remote::AwakeMode;
use flux_plugin::registry::PluginEntry;
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedSender, unbounded};
use gpui::{App, AppContext as _, Context, Entity, Global, Subscription, Task, WeakEntity};

use crate::agents::session::{ClaudeSession, FlowSessionPolicy, SessionEvent};
use crate::agents::{LatestLimits, ReadyAgents};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::region_guard::{self, Verdict};
use crate::base::settings::{self, Settings};
use crate::flows::host::{
    AgentMirror, FlowHostMirrors, HostUiCommand, build_agent_prompt, build_host_services,
    parse_agent_output,
};
use crate::flows::templates::synthetic_event_for_flow;
use crate::i18n::{tr, trf, trn};
use crate::plugins::{PluginStore, PluginStoreEvent};
use crate::workspace::Workspace;

/// Maximum number of recent sanitized run-log entries cached for the Pulse "Runs" tab.
const MAX_CACHED_RUNS: usize = 80;
/// Maximum number of in-memory step I/O snapshots cached for the Inspector's "Data" tab.
const MAX_CACHED_IO: usize = 40;
/// The environment of automation and builder sessions: no auto-memory, no claude.ai connectors.
pub(crate) const FLOW_SESSION_ENV: [(&str, &str); 2] = [
    ("CLAUDE_CODE_DISABLE_AUTO_MEMORY", "1"),
    ("ENABLE_CLAUDEAI_MCP_SERVERS", "false"),
];

/// Maximum number of shut-down completed flow session transcripts kept for "Chat ↗" inspection.
const MAX_COMPLETED_SESSIONS: usize = 20;
/// Maximum age before proactively refreshing subscription limits for an agent.
const LIMITS_REFRESH_MAX_AGE: Duration = Duration::from_secs(5 * 60);

struct GlobalFlows(Entity<FlowsModel>);

impl Global for GlobalFlows {}

/// Per-node live execution state shown as badges and rings on the visual canvas.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum LiveNodeState {
    Running,
    Done { duration_ms: u64 },
    WaitingApproval,
    Paused,
    Rejected,
    Failed,
}

/// Live or most-recent run trace for a single flow (kept in RAM for canvas highlighting).
#[derive(Debug, Clone)]
pub(crate) struct LiveFlowTrace {
    pub run_id: RunId,
    pub dry_run: bool,
    pub running: bool,
    pub selected_agent: Option<String>,
    pub status: Option<RunStatus>,
    pub node_states: HashMap<NodeId, LiveNodeState>,
    pub traversed_edges: HashSet<EdgeId>,
}

/// Live activity summary shown inside an Agent node on the canvas.
#[derive(Debug, Clone)]
pub(crate) struct ActiveNodeActivity {
    pub agent_id: String,
    pub session_id: Option<String>,
    pub label: String,
    pub working: bool,
}

struct ActiveAgentRun {
    flow_id: FlowId,
    node_id: NodeId,
    agent_id: String,
    /// A private step (API 0.9): its session is never kept for «Chat ↗» or reuse.
    private: bool,
    session: Entity<ClaudeSession>,
    branches: Vec<String>,
    max_turns: u32,
    last_activity: Option<(bool, String, Option<String>)>,
    reply: Option<Sender<Result<AgentRunResult, String>>>,
    _sub: Subscription,
}

/// Serialized FIFO flow-graph mutations executed by a single background worker so rapid edits
/// (e.g. Inspector commit + canvas drag or repeated Undo) never race on disk or clobber snapshots.
enum FlowMutation {
    Save(Box<Flow>),
    Delete(FlowId),
    SetEnabled(FlowId, bool),
    SetProjectGroups(Vec<ProjectGroup>),
}

/// Global GPUI entity representing the live state of `flux-flow`.
pub(crate) struct FlowsModel {
    service: Option<FlowService>,
    mirrors: FlowHostMirrors,
    snapshot: EngineSnapshot,
    recent_runs: Vec<RunLogEntry>,
    dry_runs: HashMap<FlowId, DryRunReport>,
    dry_run_busy: HashSet<FlowId>,
    live_traces: HashMap<FlowId, LiveFlowTrace>,
    run_io_cache: VecDeque<RunIoSnapshot>,
    last_error: Option<String>,
    ready: bool,
    /// Monotonic counter of optimistically applied mutations (`save_flow` / `delete_flow` / `set_flow_enabled`).
    mutation_gen: u64,
    /// Highest mutation generation acknowledged back from the background engine worker.
    applied_mutation_gen: u64,
    mutation_tx: Option<UnboundedSender<(u64, FlowMutation)>>,
    _mutation_pump: Option<Task<()>>,
    /// Window-independent weak handles to all active `PluginStore`s + cached enabled plugin entries.
    plugin_stores: Vec<WeakEntity<PluginStore>>,
    plugin_entries: Vec<Arc<PluginEntry>>,
    plugin_entries_gen: u64,
    /// Live flow-owned `ClaudeSession`s keyed by `(agent_id, session_id)` for reuse & reaping.
    live_sessions: HashMap<(String, String), Entity<ClaudeSession>>,
    /// Shut-down (zero OS child process) transcripts kept bounded for "Chat ↗" inspection.
    completed_sessions: VecDeque<((String, String), Entity<ClaudeSession>)>,
    /// Currently executing agent turns keyed by `RunId`.
    active_agent_runs: HashMap<RunId, ActiveAgentRun>,
    /// Private runs' pending approvals by id (API 0.9): the plugin each goes to, and whether it
    /// got it.
    private_approvals: HashMap<String, PrivateApproval>,
    /// Bumped whenever a plugin's targets for the pickers change (API 0.9).
    targets_gen: u64,
    _targets_pump: Task<()>,
    _ui_pump: Task<()>,
    _trace_pump: Option<Task<()>>,
    _startup: Option<Task<()>>,
    _observers: Vec<Subscription>,
    _quit: Subscription,
}

/// A private run's approval on its way to its plugin.
struct PrivateApproval {
    plugin: String,
    delivered: bool,
}

impl FlowsModel {
    fn empty_snapshot() -> EngineSnapshot {
        EngineSnapshot {
            kill_switch: false,
            keep_awake_held: false,
            active_runs: 0,
            active_code_runs: 0,
            active_flow_ids: Vec::new(),
            flows: Vec::new(),
            project_groups: Vec::new(),
            pending_approvals: Vec::new(),
            private_approvals: Vec::new(),
            paused_queue: Vec::new(),
            digest: Vec::new(),
        }
    }

    #[cfg(feature = "scenario")]
    pub fn is_ready(&self) -> bool {
        self.ready
    }

    pub fn snapshot(&self) -> &EngineSnapshot {
        &self.snapshot
    }

    pub fn plugin_entries(&self) -> &[Arc<PluginEntry>] {
        &self.plugin_entries
    }

    pub fn plugin_entries_gen(&self) -> u64 {
        self.plugin_entries_gen
    }

    pub fn recent_runs(&self) -> &[RunLogEntry] {
        &self.recent_runs
    }

    /// The targets (chats, tasks) `plugin_id` offers to the pickers right now (API 0.9); private
    /// ones only while the plugin shows them. In memory only.
    pub fn plugin_targets(&self, plugin_id: &str) -> Vec<AutomationTarget> {
        plugin_auto::targets_for(plugin_id)
    }

    /// Changes whenever a plugin's targets for the pickers change: observers of the model are
    /// notified at the same time.
    pub fn targets_gen(&self) -> u64 {
        self.targets_gen
    }

    pub fn last_dry_run(&self, flow_id: &FlowId) -> Option<&DryRunReport> {
        self.dry_runs.get(flow_id)
    }

    pub fn is_dry_run_busy(&self, flow_id: &FlowId) -> bool {
        self.dry_run_busy.contains(flow_id)
    }

    pub fn live_trace(&self, flow_id: &FlowId) -> Option<&LiveFlowTrace> {
        self.live_traces.get(flow_id)
    }

    pub fn clear_live_trace(&mut self, flow_id: &FlowId, cx: &mut Context<Self>) {
        let mut changed = false;
        if let Some(trace) = self.live_traces.get(flow_id)
            && !trace.running
        {
            self.live_traces.remove(flow_id);
            changed = true;
        }
        if self.dry_runs.remove(flow_id).is_some() {
            changed = true;
        }
        if changed {
            cx.notify();
        }
    }

    pub fn run_io_for(&self, run_id: &RunId) -> Option<RunIoSnapshot> {
        if let Some(cached) = self
            .run_io_cache
            .iter()
            .rev()
            .find(|snap| &snap.run_id == run_id)
        {
            return Some(cached.clone());
        }
        self.engine().and_then(|e| e.run_io(run_id))
    }

    /// Returns live activity for an executing Agent node on `flow_id`, if any.
    pub fn active_node_activity(
        &self,
        flow_id: &FlowId,
        node_id: &NodeId,
        cx: &App,
    ) -> Option<ActiveNodeActivity> {
        let active = self
            .active_agent_runs
            .values()
            .find(|r| &r.flow_id == flow_id && &r.node_id == node_id)?;
        let (working, label, session_id) = compute_session_activity(active.session.read(cx));
        Some(ActiveNodeActivity {
            agent_id: active.agent_id.clone(),
            // A private step's chat is never offered.
            session_id: session_id.filter(|_| !active.private),
            label,
            working,
        })
    }

    pub fn last_error(&self) -> Option<&str> {
        self.last_error.as_deref()
    }

    pub fn clear_error(&mut self, cx: &mut Context<Self>) {
        if self.last_error.take().is_some() {
            cx.notify();
        }
    }

    fn engine(&self) -> Option<Arc<FlowEngine>> {
        self.service.as_ref().map(|s| Arc::clone(s.engine()))
    }

    // --- Mutations called by Automations UI and plugin API ---

    pub fn save_flow(&mut self, mut flow: Flow, cx: &mut Context<Self>) {
        let Some(tx) = self.mutation_tx.clone() else {
            return;
        };
        let existing = self.snapshot.flows.iter().find(|f| f.id == flow.id);
        keep_private_targets(existing, &mut flow, cx);
        if let Some(existing) = self.snapshot.flows.iter_mut().find(|f| f.id == flow.id) {
            *existing = flow.clone();
        } else {
            self.snapshot.flows.push(flow.clone());
        }
        self.mutation_gen = self.mutation_gen.wrapping_add(1);
        let _ = tx.unbounded_send((self.mutation_gen, FlowMutation::Save(Box::new(flow))));
        cx.notify();
    }

    pub fn delete_flow(&mut self, flow_id: FlowId, cx: &mut Context<Self>) {
        let Some(tx) = self.mutation_tx.clone() else {
            return;
        };
        self.snapshot.flows.retain(|f| f.id != flow_id);
        self.dry_runs.remove(&flow_id);
        self.live_traces.remove(&flow_id);
        self.mutation_gen = self.mutation_gen.wrapping_add(1);
        let _ = tx.unbounded_send((self.mutation_gen, FlowMutation::Delete(flow_id)));
        cx.notify();
    }

    pub fn set_flow_enabled(&mut self, flow_id: FlowId, enabled: bool, cx: &mut Context<Self>) {
        let Some(tx) = self.mutation_tx.clone() else {
            return;
        };
        if let Some(existing) = self.snapshot.flows.iter_mut().find(|f| f.id == flow_id) {
            existing.enabled = enabled;
        }
        self.mutation_gen = self.mutation_gen.wrapping_add(1);
        let _ = tx.unbounded_send((
            self.mutation_gen,
            FlowMutation::SetEnabled(flow_id, enabled),
        ));
        cx.notify();
    }

    pub fn set_project_groups(&mut self, groups: Vec<ProjectGroup>, cx: &mut Context<Self>) {
        let Some(tx) = self.mutation_tx.clone() else {
            return;
        };
        self.snapshot.project_groups = groups.clone();
        self.mutation_gen = self.mutation_gen.wrapping_add(1);
        let _ = tx.unbounded_send((self.mutation_gen, FlowMutation::SetProjectGroups(groups)));
        cx.notify();
    }

    pub fn set_kill_switch(&mut self, active: bool, cx: &mut Context<Self>) {
        if let Some(service) = &self.service {
            service.post_set_kill_switch(active);
        }
        let mut changed = self.snapshot.kill_switch != active;
        self.snapshot.kill_switch = active;
        if active {
            for trace in self.live_traces.values_mut() {
                if trace.running {
                    trace.running = false;
                    changed = true;
                }
                let before = trace.node_states.len();
                trace
                    .node_states
                    .retain(|_, st| !matches!(st, LiveNodeState::Running));
                if trace.node_states.len() != before {
                    changed = true;
                }
            }
        }
        if changed {
            cx.notify();
        }
    }

    pub fn resolve_approval(
        &mut self,
        approval_id: String,
        resolution: ApprovalResolution,
        cx: &mut Context<Self>,
    ) {
        if let Some(service) = &self.service {
            service.post_approval_resolution(approval_id, resolution);
        }
        cx.notify();
    }

    pub fn process_digest(&mut self, digest_id: String, cx: &mut Context<Self>) {
        if let Some(service) = &self.service {
            service.post_process_digest(digest_id);
        }
        cx.notify();
    }

    /// «Выполнить сейчас» in Pulse: runs a paused-queue item at once, past the soft limits that
    /// paused it (`FlowEngine::run_queued_now`).
    pub fn run_queued_now(
        &mut self,
        flow_id: FlowId,
        coalesce_key: String,
        cx: &mut Context<Self>,
    ) {
        if let Some(service) = &self.service {
            service.post_run_queued_now(flow_id, coalesce_key);
        }
        cx.notify();
    }

    pub fn dismiss_digest(&mut self, digest_id: String, cx: &mut Context<Self>) {
        let Some(engine) = self.engine() else {
            return;
        };
        let task = cx.background_spawn(async move {
            engine.dismiss_digest_entry(&digest_id);
            engine.snapshot()
        });
        cx.spawn(async move |this, cx| {
            let snapshot = task.await;
            let _ = this.update(cx, |this, cx| {
                this.snapshot = snapshot;
                plugin_auto::broadcast(AutomationEvent::Changed);
                cx.notify();
            });
        })
        .detach();
    }

    pub fn run_dry_run(&mut self, flow_id: FlowId, sample_text: String, cx: &mut Context<Self>) {
        let Some(service) = &self.service else {
            return;
        };
        let Some(flow) = self
            .snapshot
            .flows
            .iter()
            .find(|f| f.id == flow_id)
            .cloned()
        else {
            return;
        };
        if !self.dry_run_busy.insert(flow_id.clone()) {
            return;
        }
        let now_unix = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let event = synthetic_event_for_flow(&flow, &sample_text, now_unix);
        let (tx, rx) = std::sync::mpsc::channel();
        service.post_dry_run(flow_id.clone(), event, DryRunOptions::default(), tx);
        cx.notify();

        let wait = cx.background_spawn(async move { rx.recv().ok() });
        cx.spawn(async move |this, cx| {
            let outcome = wait.await;
            let _ = this.update(cx, |this, cx| {
                this.dry_run_busy.remove(&flow_id);
                match outcome {
                    Some(Ok(report)) => {
                        this.last_error = None;
                        this.dry_runs.insert(flow_id, report);
                    }
                    Some(Err(err)) => {
                        this.last_error = Some(err);
                    }
                    None => {
                        this.last_error = Some(tr("Dry run aborted.").to_string());
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Injects a synthetic trigger event directly into the running engine (scenario testing).
    #[cfg(feature = "scenario")]
    pub fn post_test_event(&self, event: TriggerEvent) {
        if let Some(service) = &self.service {
            service.post_event(event);
        }
    }

    /// Looks up a live or recently completed (shut-down) flow-owned `ClaudeSession` for "Chat ↗".
    pub fn live_session(&self, agent_id: &str, session_id: &str) -> Option<Entity<ClaudeSession>> {
        let key = (agent_id.to_string(), session_id.to_string());
        if let Some(session) = self.live_sessions.get(&key) {
            return Some(session.clone());
        }
        self.completed_sessions
            .iter()
            .rev()
            .find(|(k, _)| k == &key)
            .map(|(_, s)| s.clone())
    }

    fn archive_closed_session(
        &mut self,
        key: (String, String),
        session: Entity<ClaudeSession>,
        cx: &mut Context<Self>,
    ) {
        session.update(cx, |s, _| s.shutdown());
        self.completed_sessions.retain(|(k, _)| k != &key);
        self.completed_sessions.push_back((key, session));
        while self.completed_sessions.len() > MAX_COMPLETED_SESSIONS {
            self.completed_sessions.pop_front();
        }
    }

    // --- Internal wiring & pumps ---

    fn attach_service(
        &mut self,
        service: FlowService,
        snapshot: EngineSnapshot,
        runs: Vec<RunLogEntry>,
        subs: Vec<flux_flow::TriggerSubscription>,
        mut trace_rx: futures::channel::mpsc::UnboundedReceiver<TraceEvent>,
        cx: &mut Context<Self>,
    ) {
        let engine = Arc::clone(service.engine());
        self.service = Some(service);
        self.ready = true;
        self.recent_runs = runs;
        self.apply_snapshot_and_subscriptions(snapshot, subs, cx);
        // Replay pre-loaded pending approvals to any watcher (`flux.remote`) that subscribed
        // before `FlowService` finished opening persisted state (watchers deduplicate by id).
        for event in watcher_replay_events(&self.snapshot) {
            plugin_auto::broadcast(event);
        }

        let (mut_tx, mut mut_rx) = unbounded::<(u64, FlowMutation)>();
        let (res_tx, mut res_rx) = unbounded::<(
            u64,
            Result<(EngineSnapshot, Vec<flux_flow::TriggerSubscription>), (String, EngineSnapshot)>,
        )>();
        self.mutation_tx = Some(mut_tx);

        cx.background_spawn(async move {
            while let Some((seq, op)) = mut_rx.next().await {
                let res = match op {
                    FlowMutation::Save(flow) => engine.save_flow(*flow),
                    FlowMutation::Delete(flow_id) => engine.delete_flow(&flow_id),
                    FlowMutation::SetEnabled(flow_id, enabled) => {
                        engine.set_flow_enabled(&flow_id, enabled)
                    }
                    FlowMutation::SetProjectGroups(groups) => engine.set_project_groups(groups),
                };
                let outcome = match res {
                    Ok(()) => Ok((engine.snapshot(), engine.active_trigger_subscriptions())),
                    Err(err) => Err((err, engine.snapshot())),
                };
                if res_tx.unbounded_send((seq, outcome)).is_err() {
                    break;
                }
            }
        })
        .detach();

        self._mutation_pump = Some(cx.spawn(async move |this, cx| {
            while let Some((seq, outcome)) = res_rx.next().await {
                let alive = this
                    .update(cx, |this, cx| {
                        this.applied_mutation_gen = seq;
                        match outcome {
                            Ok((snapshot, subs)) => {
                                this.last_error = None;
                                if let Some(service) = &this.service {
                                    service.wake();
                                }
                                if seq == this.mutation_gen {
                                    this.apply_snapshot_and_subscriptions(snapshot, subs, cx);
                                } else {
                                    sync_plugin_subscriptions(&subs, cx);
                                    plugin_auto::broadcast(AutomationEvent::Changed);
                                }
                            }
                            Err((err, fallback_snapshot)) => {
                                this.last_error = Some(err);
                                if seq == this.mutation_gen {
                                    this.snapshot = fallback_snapshot;
                                }
                                cx.notify();
                            }
                        }
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        }));

        self._trace_pump = Some(cx.spawn(async move |this, cx| {
            while let Some(event) = trace_rx.next().await {
                if this
                    .update(cx, |this, cx| this.on_trace_event(event, cx))
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    fn apply_snapshot_and_subscriptions(
        &mut self,
        snapshot: EngineSnapshot,
        subs: Vec<flux_flow::TriggerSubscription>,
        cx: &mut Context<Self>,
    ) {
        self.snapshot = snapshot;
        sync_plugin_subscriptions(&subs, cx);
        plugin_auto::broadcast(AutomationEvent::Changed);
        self.sync_private_approvals(cx);
        cx.notify();
    }

    /// Delivers private runs' approvals to their plugins and tells them of the ones that are gone
    /// (resolved, expired, their run cancelled), by the engine's current snapshot.
    fn sync_private_approvals(&mut self, cx: &mut Context<Self>) {
        let current: Vec<ApprovalSummary> = self.snapshot.private_approvals.clone();
        let gone: Vec<String> = self
            .private_approvals
            .keys()
            .filter(|id| !current.iter().any(|a| &a.approval_id == *id))
            .cloned()
            .collect();
        for id in gone {
            if let Some(approval) = self.private_approvals.remove(&id) {
                plugin_auto::forget_private_approval(&id);
                if approval.delivered {
                    send_to_plugin(&approval.plugin, PluginEvent::FlowApprovalResolved(id), cx);
                }
            }
        }
        for approval in &current {
            let delivered = self
                .private_approvals
                .get(&approval.approval_id)
                .is_some_and(|a| a.delivered);
            if !delivered {
                self.deliver_private_approval(approval, cx);
            }
        }
    }

    /// Hands a private approval to its plugin (API 0.9 or later): the service, or a window's
    /// instance when it has none. Not running — it waits for the next sync or the service's start.
    fn deliver_private_approval(&mut self, approval: &ApprovalSummary, cx: &mut Context<Self>) {
        let Some(plugin) = approval.plugin_id.clone() else {
            return;
        };
        let item = to_plugin_approval(approval, &self.snapshot);
        let delivered = plugin_takes_private_approvals(&plugin, cx)
            && send_to_plugin(
                &plugin,
                PluginEvent::FlowApproval(plugin_auto::to_wit_approval(item)),
                cx,
            );
        if delivered {
            plugin_auto::allow_private_approval(&plugin, &approval.approval_id);
        }
        self.private_approvals.insert(
            approval.approval_id.clone(),
            PrivateApproval { plugin, delivered },
        );
    }

    /// A plugin's service (re)started: it gets its pending private approvals again.
    fn redeliver_private_approvals(&mut self, plugin: &str, cx: &mut Context<Self>) {
        let pending: Vec<ApprovalSummary> = self
            .snapshot
            .private_approvals
            .iter()
            .filter(|a| a.plugin_id.as_deref() == Some(plugin))
            .cloned()
            .collect();
        for approval in &pending {
            self.deliver_private_approval(approval, cx);
        }
    }

    /// The grants of `flow_id`'s calls of `plugin_id`'s tools: the targets the flow binds by the
    /// plugin's triggers' `target-field`s and its action blocks' target argument.
    fn flow_grants_for(&self, flow_id: &FlowId, plugin_id: &str, cx: &App) -> Vec<String> {
        self.snapshot
            .flows
            .iter()
            .find(|f| &f.id == flow_id)
            .and_then(|flow| flow_grants(flow, cx).remove(plugin_id))
            .unwrap_or_default()
    }

    fn on_trace_event(&mut self, event: TraceEvent, cx: &mut Context<Self>) {
        if let Some(engine) = self.engine() {
            let mut next = engine.snapshot();
            // Never let a trace event revert optimistically saved flows/groups still in the FIFO queue.
            if self.applied_mutation_gen != self.mutation_gen {
                next.flows = std::mem::take(&mut self.snapshot.flows);
                next.project_groups = std::mem::take(&mut self.snapshot.project_groups);
            }
            self.snapshot = next;
        }
        match &event {
            TraceEvent::RunStarted {
                run_id,
                flow_id,
                dry_run,
                ..
            } => {
                // Never clobber an active real run's live trace with a concurrent Dry Run.
                let protect_live_real = *dry_run
                    && self
                        .live_traces
                        .get(flow_id)
                        .is_some_and(|t| t.running && !t.dry_run);
                if !protect_live_real {
                    self.live_traces.insert(
                        flow_id.clone(),
                        LiveFlowTrace {
                            run_id: run_id.clone(),
                            dry_run: *dry_run,
                            running: true,
                            selected_agent: None,
                            status: Some(RunStatus::Running),
                            node_states: HashMap::new(),
                            traversed_edges: HashSet::new(),
                        },
                    );
                }
                if !dry_run {
                    plugin_auto::broadcast(AutomationEvent::Changed);
                }
            }
            TraceEvent::NodeStarted {
                run_id,
                flow_id,
                node_id,
                ..
            } => {
                if let Some(trace) = self.live_traces.get_mut(flow_id)
                    && &trace.run_id == run_id
                {
                    trace.running = true;
                    trace.status = Some(RunStatus::Running);
                    trace
                        .node_states
                        .insert(node_id.clone(), LiveNodeState::Running);
                }
            }
            TraceEvent::NodeFinished {
                run_id,
                flow_id,
                node_id,
                duration_ms,
                ..
            } => {
                if let Some(trace) = self.live_traces.get_mut(flow_id)
                    && &trace.run_id == run_id
                {
                    trace.node_states.insert(
                        node_id.clone(),
                        LiveNodeState::Done {
                            duration_ms: *duration_ms,
                        },
                    );
                }
            }
            TraceEvent::NodePaused {
                run_id,
                flow_id,
                node_id,
                ..
            } => {
                if let Some(trace) = self.live_traces.get_mut(flow_id)
                    && &trace.run_id == run_id
                {
                    trace.running = false;
                    trace.status = Some(RunStatus::Paused);
                    trace
                        .node_states
                        .insert(node_id.clone(), LiveNodeState::Paused);
                }
            }
            TraceEvent::EdgeTraversed {
                run_id,
                flow_id,
                edge_id,
                ..
            } => {
                if let Some(trace) = self.live_traces.get_mut(flow_id)
                    && &trace.run_id == run_id
                {
                    trace.traversed_edges.insert(edge_id.clone());
                }
            }
            TraceEvent::AgentSelected {
                run_id,
                flow_id,
                agent_id,
                ..
            } => {
                if let Some(trace) = self.live_traces.get_mut(flow_id)
                    && &trace.run_id == run_id
                {
                    trace.selected_agent = Some(agent_id.clone());
                }
            }
            TraceEvent::ApprovalRequested { approval, dry_run } => {
                if let Some(trace) = self.live_traces.get_mut(&approval.flow_id)
                    && trace.run_id == approval.run_id
                {
                    trace
                        .node_states
                        .insert(approval.node_id.clone(), LiveNodeState::WaitingApproval);
                    trace.status = Some(RunStatus::WaitingApproval);
                    trace.running = false;
                }
                if let Some(engine) = self.engine()
                    && let Some(io) = engine.run_io(&approval.run_id)
                {
                    self.run_io_cache
                        .retain(|existing| existing.run_id != approval.run_id);
                    self.run_io_cache.push_back(io);
                    while self.run_io_cache.len() > MAX_CACHED_IO {
                        self.run_io_cache.pop_front();
                    }
                }
                // Private approvals go to their owning plugin via `sync_private_approvals`;
                // remote watchers only receive an anonymized reminder with no chat or draft text.
                if !dry_run {
                    if approval.private {
                        plugin_auto::broadcast(AutomationEvent::Notice(private_approval_notice(1)));
                    } else {
                        let item = to_plugin_approval(approval, &self.snapshot);
                        plugin_auto::broadcast(AutomationEvent::Approval(item));
                    }
                }
            }
            TraceEvent::ApprovalResolved {
                approval_id,
                run_id,
                flow_id,
                approved,
            } => {
                if let Some(trace) = self.live_traces.get_mut(flow_id)
                    && &trace.run_id == run_id
                {
                    for state in trace.node_states.values_mut() {
                        if *state == LiveNodeState::WaitingApproval {
                            *state = if *approved {
                                LiveNodeState::Done { duration_ms: 0 }
                            } else {
                                LiveNodeState::Rejected
                            };
                        }
                    }
                    // Keep `running = false` until `NodeStarted` fires on actual resume, so a
                    // resumed run queued behind concurrency/context limits never spins idle frames.
                    if !*approved {
                        trace.running = false;
                        trace.status = Some(RunStatus::Rejected);
                    }
                }
                if !self.private_approvals.contains_key(approval_id) {
                    plugin_auto::broadcast(AutomationEvent::ApprovalResolved(approval_id.clone()));
                }
            }
            TraceEvent::KillSwitchChanged { active } => {
                if *active {
                    for trace in self.live_traces.values_mut() {
                        trace.running = false;
                        trace
                            .node_states
                            .retain(|_, st| !matches!(st, LiveNodeState::Running));
                    }
                }
                if let Some(engine) = self.engine() {
                    let subs = engine.active_trigger_subscriptions();
                    sync_plugin_subscriptions(&subs, cx);
                }
                plugin_auto::broadcast(AutomationEvent::Changed);
            }
            TraceEvent::RunFinished {
                run_id,
                flow_id,
                status,
                dry_run,
                ..
            } => {
                if let Some(trace) = self.live_traces.get_mut(flow_id)
                    && &trace.run_id == run_id
                {
                    trace.running = false;
                    trace.status = Some(status.clone());
                    match status {
                        RunStatus::Failed => {
                            for state in trace.node_states.values_mut() {
                                if *state == LiveNodeState::Running {
                                    *state = LiveNodeState::Failed;
                                }
                            }
                        }
                        RunStatus::Rejected => {
                            for state in trace.node_states.values_mut() {
                                if *state == LiveNodeState::Running {
                                    *state = LiveNodeState::Rejected;
                                }
                            }
                        }
                        RunStatus::Paused => {
                            for state in trace.node_states.values_mut() {
                                if *state == LiveNodeState::Running {
                                    *state = LiveNodeState::Paused;
                                }
                            }
                        }
                        _ => {
                            // Clear any stale Running badges after Cancelled / Skipped.
                            trace
                                .node_states
                                .retain(|_, st| !matches!(st, LiveNodeState::Running));
                        }
                    }
                }
                if let Some(engine) = self.engine()
                    && let Some(io) = engine.run_io(run_id)
                {
                    self.run_io_cache
                        .retain(|existing| &existing.run_id != run_id);
                    self.run_io_cache.push_back(io);
                    while self.run_io_cache.len() > MAX_CACHED_IO {
                        self.run_io_cache.pop_front();
                    }
                }
                if !dry_run {
                    plugin_auto::broadcast(AutomationEvent::Changed);
                    self.refresh_recent_runs(cx);
                }
            }
            TraceEvent::EventQueued { .. } | TraceEvent::DigestEntryAdded { .. } => {
                plugin_auto::broadcast(AutomationEvent::Changed);
            }
            _ => {}
        }
        self.sync_private_approvals(cx);
        cx.notify();
    }

    fn refresh_recent_runs(&mut self, cx: &mut Context<Self>) {
        let Some(engine) = self.engine() else {
            return;
        };
        let task = cx.background_spawn(async move { engine.run_log(MAX_CACHED_RUNS) });
        cx.spawn(async move |this, cx| {
            if let Ok(runs) = task.await {
                let _ = this.update(cx, |this, cx| {
                    this.recent_runs = runs;
                    cx.notify();
                });
            }
        })
        .detach();
    }

    fn sync_all_mirrors(&mut self, wake_if_changed: bool, cx: &mut Context<Self>) {
        let agents_changed = self.sync_agent_mirror(cx);
        let limits_changed = self.sync_limits_mirror(cx);
        let region_changed = self.sync_region_mirror(cx);
        self.sync_tool_writes_mirror(cx);
        if wake_if_changed
            && (agents_changed || limits_changed || region_changed)
            && let Some(service) = &self.service
        {
            service.wake();
        }
    }

    fn sync_agent_mirror(&self, cx: &App) -> bool {
        let ready_set = cx.try_global::<ReadyAgents>();
        let mut agents = HashMap::new();
        for factory in crate::base::agent_registry::all_factories(cx) {
            let desc = factory.descriptor();
            let id = desc.id.as_str().to_string();
            let config = crate::base::settings::agent_config(&id, cx);
            let ready = ready_set.is_some_and(|r| r.contains(&id))
                || crate::agents::cached_agent_state(&id, config.path.as_deref())
                    .is_some_and(|s| matches!(s.cli, crate::agents::CliState::Ready { .. }));
            agents.insert(
                id,
                AgentMirror {
                    enabled: config.enabled,
                    ready,
                    capabilities: *factory.capabilities(),
                    supports_private_sessions: factory.supports_private_sessions(),
                },
            );
        }
        #[cfg_attr(not(feature = "scenario"), allow(unused_mut))]
        let mut default_agent = crate::base::agent_registry::default_enabled_factory(cx)
            .map(|f| f.descriptor().id.clone())
            .filter(|id| {
                agents
                    .get(id.as_str())
                    .is_some_and(|a| a.enabled && a.ready)
            });

        #[cfg(feature = "scenario")]
        if std::env::var("FLUX_FLOW_FAKE_AGENT").as_deref() == Ok("1") {
            let entry = agents
                .entry("claude".into())
                .or_insert_with(|| AgentMirror {
                    enabled: true,
                    ready: true,
                    capabilities: flux_agent::Capabilities::default(),
                    supports_private_sessions: true,
                });
            entry.enabled = true;
            entry.ready = true;
            if default_agent.is_none() {
                default_agent = Some(AgentId::new("claude"));
            }
        }

        self.mirrors.update_agents(agents, default_agent)
    }

    fn sync_limits_mirror(&self, cx: &App) -> bool {
        let mut map = HashMap::new();
        for factory in crate::base::agent_registry::all_factories(cx) {
            let id = factory.descriptor().id.as_str();
            if let Some((at, limits)) = crate::agents::latest_limits_for(id, cx) {
                map.insert(id.to_string(), (at, limits.clone()));
            }
        }
        self.mirrors.update_limits(map)
    }

    fn sync_region_mirror(&self, cx: &App) -> bool {
        let mut map = HashMap::new();
        for factory in crate::base::agent_registry::all_factories(cx) {
            let id = factory.descriptor().id.as_str();
            let verdict = match region_guard::verdict_for(id, cx) {
                Verdict::Off | Verdict::Allowed(_) => RegionVerdict::Allowed,
                Verdict::Checking => RegionVerdict::Checking,
                Verdict::Blocked(check) => RegionVerdict::Blocked {
                    country: Some(check.location.country),
                },
                Verdict::Unknown(_) => RegionVerdict::Blocked { country: None },
            };
            map.insert(id.to_string(), verdict);
        }
        #[cfg(feature = "scenario")]
        if std::env::var("FLUX_FLOW_FAKE_AGENT").as_deref() == Ok("1") {
            map.insert("claude".into(), RegionVerdict::Allowed);
            map.insert("gemini".into(), RegionVerdict::Allowed);
        }
        self.mirrors.update_regions(map)
    }

    fn sync_tool_writes_mirror(&mut self, cx: &mut Context<Self>) {
        let mut seen = HashSet::new();
        let mut entries: Vec<Arc<PluginEntry>> = Vec::new();
        for entry in crate::plugins::plugin_services::running_tool_services(cx) {
            if seen.insert(entry.id().to_string()) {
                entries.push(entry);
            }
        }
        self.plugin_stores.retain(|weak| weak.upgrade().is_some());
        for weak in &self.plugin_stores {
            if let Some(store) = weak.upgrade() {
                for plugin in store.read(cx).plugins() {
                    let id = plugin.entry.id();
                    if settings::plugin_enabled(id, cx) && seen.insert(id.to_string()) {
                        entries.push(Arc::clone(&plugin.entry));
                    }
                }
            }
        }
        entries.sort_by(|a, b| a.id().cmp(b.id()));

        let mut map = HashMap::new();
        for entry in &entries {
            for tool in &entry.manifest.tools {
                map.entry((entry.id().to_string(), tool.name.clone()))
                    .or_insert(tool.write);
            }
        }
        self.mirrors.update_tool_writes(map);

        let changed = self.plugin_entries.len() != entries.len()
            || self
                .plugin_entries
                .iter()
                .zip(entries.iter())
                .any(|(a, b)| !Arc::ptr_eq(a, b) && a.manifest != b.manifest);
        if changed {
            self.plugin_entries = entries;
            self.plugin_entries_gen = self.plugin_entries_gen.wrapping_add(1);
            cx.notify();
        }
    }

    // --- Handling commands from flux-flow worker threads ---

    fn handle_ui_command(&mut self, cmd: HostUiCommand, cx: &mut Context<Self>) {
        match cmd {
            HostUiCommand::SetKeepAwake(hold) => {
                let mode = if hold {
                    AwakeMode::OnPower
                } else {
                    AwakeMode::Off
                };
                crate::app::power::set_awake("flux.flows", mode, cx);
            }
            HostUiCommand::RefreshLimitsIfStale(agent_id) => {
                crate::agents::hub::refresh_limits_if_stale(&agent_id, LIMITS_REFRESH_MAX_AGE, cx);
            }
            HostUiCommand::StartAgentRun {
                request,
                cwd,
                worktree_root,
                cargo_target_dir,
                reply,
            } => self.start_agent_run(*request, cwd, worktree_root, cargo_target_dir, reply, cx),
            HostUiCommand::CancelAgentRun(run_id) => self.cancel_agent_run(&run_id, cx),
            HostUiCommand::CloseSession {
                agent_id,
                session_id,
            } => {
                let key = (agent_id.as_str().to_string(), session_id);
                if let Some(session) = self.live_sessions.remove(&key) {
                    self.archive_closed_session(key, session, cx);
                }
            }
            HostUiCommand::StartPluginTool {
                flow_id,
                plugin_id,
                tool_name,
                arguments,
                auto_confirm,
                started,
                outcome,
            } => {
                let grants = self.flow_grants_for(&flow_id, &plugin_id, cx);
                let res = crate::plugins::tools::start_flow_call(
                    &plugin_id,
                    &tool_name,
                    arguments,
                    auto_confirm,
                    grants,
                    outcome,
                    cx,
                );
                let _ = started.send(res);
            }
            HostUiCommand::CancelPluginTool(call_id) => {
                crate::plugins::tools::cancel_flow_call(call_id, cx);
            }
            HostUiCommand::Notify(notification) => {
                self.deliver_notification(notification, cx);
            }
        }
    }

    fn start_agent_run(
        &mut self,
        request: AgentRunRequest,
        cwd: PathBuf,
        worktree_root: Option<PathBuf>,
        cargo_target_dir: Option<PathBuf>,
        reply: Sender<Result<AgentRunResult, String>>,
        cx: &mut Context<Self>,
    ) {
        let agent_id = request.agent_id.as_str().to_string();
        let Some(factory) = crate::base::agent_registry::factory(&agent_id, cx) else {
            let _ = reply.send(Err(format!("Unknown agent \"{agent_id}\".")));
            return;
        };
        if request.private && !factory.supports_private_sessions() {
            let _ = reply.send(Err(trf(
                "{0} isn't available for hidden chats yet — choose another agent.",
                &[&factory.descriptor().name],
            )));
            return;
        }
        let is_read_only = !request.policy.allow_file_edits
            && !request.policy.allow_shell_writes
            && !request.policy.allow_git_push;

        // Resolve required permission mode explicitly; for `WorktreeCode` sessions ALWAYS start
        // in `ModeRole::Default` (never `AcceptEdits` auto-approval) so every file edit and shell
        // call goes through `flow_permission_decision` for worktree containment & git-push checks.
        let modes = factory.default_modes();
        let desired_role = if is_read_only {
            request.policy.mode_role
        } else {
            ModeRole::Default
        };
        let resolved_mode = find_mode_by_role(&modes, desired_role)
            .or_else(|| find_mode_by_role(&modes, ModeRole::Default))
            .map(|m| m.id.clone());
        let Some(mode_id) = resolved_mode else {
            let _ = reply.send(Err(format!(
                "Agent \"{agent_id}\" does not support a safe automation permission mode."
            )));
            return;
        };

        let policy = FlowSessionPolicy {
            read_only: is_read_only,
            tainted: request.policy.tainted_by_foreign_text,
            allow_workspace_tools: !request.policy.tainted_by_foreign_text
                && request.project_path.is_some(),
            origin_plugin_id: request.policy.origin_plugin_id.clone(),
            origin_target: request.policy.origin_target.clone(),
            worktree_root,
            allow_git_push: request.policy.allow_git_push,
            protected_branches: request.policy.protected_branches.clone(),
            grants: self
                .snapshot
                .flows
                .iter()
                .find(|f| f.id == request.flow_id)
                .map(|flow| flow_grants(flow, cx))
                .unwrap_or_default(),
            private: request.private,
        };

        // Try reusing an existing live flow session ONLY when `cwd`, `mode_id`, and CLI-level
        // sandbox/taint restrictions match (and no active run is currently driving that session).
        // A private step never reuses one.
        let resume_session_id = request
            .resume_session_id
            .clone()
            .filter(|_| !request.private);
        let reused = resume_session_id.as_deref().and_then(|sid| {
            let key = (agent_id.clone(), sid.to_string());
            let existing = self.live_sessions.get(&key).cloned()?;
            let busy = self
                .active_agent_runs
                .values()
                .any(|run| run.session.entity_id() == existing.entity_id());
            if busy {
                return None;
            }
            if existing
                .read(cx)
                .can_reuse_for_flow(&cwd, &mode_id, &policy)
            {
                Some(existing)
            } else {
                // Policy escalated (e.g. untainted -> tainted) or cwd/mode changed: shut down the
                // old CLI process so a fresh hardened process starts with matching `--tools`.
                if let Some(old) = self.live_sessions.remove(&key) {
                    old.update(cx, |s, _| s.shutdown());
                }
                None
            }
        });

        let session = match reused {
            Some(existing) => {
                existing.update(cx, |s, _| {
                    s.update_flow_policy(policy.clone());
                    s.reset_flow_turn_telemetry();
                });
                existing
            }
            None => {
                let mut settings = crate::base::agent_registry::agent_settings(&agent_id, cx);
                settings.extra_args.clear();
                let (builtin_tools, disallowed_tools) = policy.cli_tool_restrictions();
                let mut extra_env = Vec::new();
                if let Some(target_dir) = &cargo_target_dir {
                    extra_env.push((
                        "CARGO_TARGET_DIR".to_string(),
                        target_dir.display().to_string(),
                    ));
                }
                // An automation doesn't keep memories or reach the account's connectors.
                extra_env.extend(FLOW_SESSION_ENV.map(|(k, v)| (k.to_string(), v.to_string())));
                let step = crate::flows::models::resolve_step_model(
                    &agent_id,
                    request.model.as_deref(),
                    request.effort.as_deref(),
                    cx,
                );
                let mut options = SessionStartOptions {
                    cwd: cwd.clone(),
                    session_id: resume_session_id.clone(),
                    resume: resume_session_id.is_some(),
                    // Agents with native ephemeral mode (Claude, ChatGPT) never write to disk;
                    // agents that only persist on disk (Gemini) run normally and get wiped via
                    // `delete_session` as soon as the private step finishes
                    // (`cleanup_private_session`).
                    ephemeral: request.private && factory.supports_ephemeral_sessions(),
                    model: step.model,
                    effort: step.effort,
                    mode: Some(mode_id),
                    settings,
                    extra_env,
                    strip_user_extra_args: true,
                    builtin_tools,
                    disallowed_tools,
                    ..SessionStartOptions::default()
                };
                if options.effort.is_none()
                    && !step.no_efforts
                    && !factory.default_efforts().is_empty()
                {
                    options.effort = Some(
                        options
                            .settings
                            .effort
                            .clone()
                            .unwrap_or_else(|| crate::agents::DEFAULT_EFFORT.to_string()),
                    );
                }
                let plugin_store = find_plugin_store_for_cwd(&cwd, cx);
                cx.new(|cx| ClaudeSession::new_flow(factory, options, plugin_store, policy, cx))
            }
        };

        let run_id = request.run_id.clone();
        let run_id_sub = run_id.clone();
        let agent_id_sub = agent_id.clone();
        let private = request.private;
        let sub = cx.subscribe(&session, move |this, session, event, cx| {
            this.on_flow_session_event(&run_id_sub, &agent_id_sub, session, event, cx);
        });

        let mut prompt = build_agent_prompt(&request.prompt, &request.branches);
        let supports_images = session.read(cx).capabilities().images;
        let mut images = Vec::new();
        if supports_images && !request.attachments.is_empty() {
            let mut captions = Vec::new();
            for att in &request.attachments {
                images.push(ImageAttachment {
                    media_type: att.media_type.clone(),
                    data: att.data.clone().into(),
                });
                if let Some(caption) = &att.caption
                    && !caption.trim().is_empty()
                {
                    captions.push(caption.trim().to_string());
                }
            }
            if !captions.is_empty() {
                prompt.push_str("\n\n[Attached media: ");
                prompt.push_str(&captions.join("; "));
                prompt.push(']');
            }
        }
        let initial_activity = Some(compute_session_activity(session.read(cx)));
        self.active_agent_runs.insert(
            run_id.clone(),
            ActiveAgentRun {
                flow_id: request.flow_id.clone(),
                node_id: request.node_id.clone(),
                agent_id: agent_id.clone(),
                private,
                session: session.clone(),
                branches: request.branches,
                max_turns: request.max_turns,
                last_activity: initial_activity,
                reply: Some(reply),
                _sub: sub,
            },
        );
        if !private && let Some(sid) = session.read(cx).cli_id().map(str::to_string) {
            self.live_sessions.insert((agent_id, sid), session.clone());
        }

        session.update(cx, |session, cx| {
            session.reset_flow_turn_telemetry();
            session.send_flow(
                UserInput {
                    text: prompt,
                    images,
                    priority: None,
                },
                cx,
            );
        });
    }

    fn on_flow_session_event(
        &mut self,
        run_id: &RunId,
        agent_id: &str,
        session: Entity<ClaudeSession>,
        event: &SessionEvent,
        cx: &mut Context<Self>,
    ) {
        // A private step's session is the run's alone: never kept for reuse or «Chat ↗», shut
        // down as soon as its turn ends.
        let private = self
            .active_agent_runs
            .get(run_id)
            .is_some_and(|run| run.private);
        if !private && let Some(sid) = session.read(cx).cli_id().map(str::to_string) {
            self.live_sessions
                .insert((agent_id.to_string(), sid), session.clone());
        }
        let private_done = private
            && matches!(
                event,
                SessionEvent::TurnFinished { .. } | SessionEvent::Exited | SessionEvent::Unsent(_)
            );
        if private_done {
            // After the step's result is read below: shut down and wipe any saved conversation.
            let session = session.clone();
            cx.defer(move |cx| Self::cleanup_private_session(session, cx));
        }
        match event {
            SessionEvent::Changed => {
                // Enforce `max_turns` tool-round budget across all agent backends.
                let exceeded = self.active_agent_runs.get(run_id).and_then(|active| {
                    (active.max_turns > 0).then(|| {
                        let rounds = count_turn_rounds(session.read(cx).model());
                        (rounds > active.max_turns).then_some((rounds, active.max_turns))
                    })?
                });
                if let Some((rounds, limit)) = exceeded
                    && let Some(mut active) = self.active_agent_runs.remove(run_id)
                {
                    session.update(cx, |s, cx| {
                        s.interrupt(cx);
                    });
                    if active.private {
                        Self::cleanup_private_session(session, cx);
                    }
                    if let Some(reply) = active.reply.take() {
                        let _ = reply.send(Err(format!(
                            "Agent exceeded maximum turns limit ({rounds} > {limit})."
                        )));
                    }
                    cx.notify();
                    return;
                }
                // Only notify observers (all Workspace windows) when the displayed activity
                // label, working flag, or session id actually changes — never per streamed token.
                let next_activity = compute_session_activity(session.read(cx));
                if let Some(active) = self.active_agent_runs.get_mut(run_id)
                    && active.last_activity.as_ref() != Some(&next_activity)
                {
                    active.last_activity = Some(next_activity);
                    cx.notify();
                }
            }
            SessionEvent::TurnFinished { is_error } => {
                let Some(mut active) = self.active_agent_runs.remove(run_id) else {
                    return;
                };
                let (session_id, text, turn_error, read_foreign_text, turns_used) = {
                    let s = session.read(cx);
                    let sid = s.cli_id().unwrap_or_default().to_string();
                    let text = last_turn_assistant_text(s.model());
                    let err = is_error.then(|| last_turn_error(s.model(), &text));
                    let rounds = count_turn_rounds(s.model()).max(1);
                    (sid, text, err, s.flow_turn_read_foreign_text(), rounds)
                };
                let result = if let Some(err) = turn_error {
                    Err(err)
                } else {
                    let (chosen_branch, structured) = parse_agent_output(&text, &active.branches);
                    Ok(AgentRunResult {
                        session_id,
                        text,
                        structured,
                        chosen_branch,
                        turns_used,
                        changed_files: Vec::new(),
                        read_foreign_text,
                        sent_outbound_write: false,
                        // The host fills in the folder it chose for the step.
                        cwd: None,
                    })
                };
                if let Some(reply) = active.reply.take() {
                    let _ = reply.send(result);
                }
                cx.notify();
            }
            SessionEvent::Exited => {
                let Some(mut active) = self.active_agent_runs.remove(run_id) else {
                    return;
                };
                let (sid, err) = {
                    let s = session.read(cx);
                    let sid = s.cli_id().map(str::to_string);
                    let err = last_exit_error(s.model());
                    (sid, err)
                };
                if let Some(sid) = sid {
                    let key = (agent_id.to_string(), sid);
                    if let Some(dead) = self.live_sessions.remove(&key) {
                        self.archive_closed_session(key, dead, cx);
                    }
                }
                if let Some(reply) = active.reply.take() {
                    let _ = reply.send(Err(err));
                }
                cx.notify();
            }
            SessionEvent::Unsent(_) => {
                let Some(mut active) = self.active_agent_runs.remove(run_id) else {
                    return;
                };
                if let Some(sid) = session.read(cx).cli_id().map(str::to_string) {
                    let key = (agent_id.to_string(), sid);
                    if let Some(dead) = self.live_sessions.remove(&key) {
                        self.archive_closed_session(key, dead, cx);
                    }
                } else {
                    session.update(cx, |s, _| s.shutdown());
                }
                if let Some(reply) = active.reply.take() {
                    let _ = reply.send(Err(
                        "Agent was blocked by the country check before sending.".into(),
                    ));
                }
                cx.notify();
            }
            SessionEvent::ToolCall { request, .. } => {
                // Built-in workspace tools are not executed inside detached background flow runs
                // unless routed through a workspace; reply cleanly so the turn never hangs.
                session.update(cx, |s, cx| {
                    s.answer_tool(
                        request,
                        flux_agent::ToolOutput::error(
                            "Editor workspace tools are unavailable during background flow runs.",
                        ),
                        cx,
                    );
                });
            }
            _ => {}
        }
    }

    fn cancel_agent_run(&mut self, run_id: &RunId, cx: &mut Context<Self>) {
        if let Some(mut active) = self.active_agent_runs.remove(run_id) {
            active.session.update(cx, |s, cx| {
                s.interrupt(cx);
            });
            if active.private {
                Self::cleanup_private_session(active.session, cx);
            }
            if let Some(reply) = active.reply.take() {
                let _ = reply.send(Err("Automation run cancelled.".into()));
            }
            cx.notify();
        }
    }

    /// Shuts down a private step's session and deletes its saved conversation on disk when the
    /// agent backend does not support native ephemeral mode (e.g. Gemini).
    fn cleanup_private_session(session: Entity<ClaudeSession>, cx: &mut App) {
        let (factory, ephemeral, settings, cwd, id) = {
            let s = session.read(cx);
            let factory = Arc::clone(s.factory());
            let ephemeral = factory.supports_ephemeral_sessions();
            let settings = crate::base::agent_registry::agent_settings(s.agent_id().as_str(), cx);
            let cwd = s.model().info.cwd.clone();
            let id = s.cli_id().map(str::to_string);
            (factory, ephemeral, settings, cwd, id)
        };
        session.update(cx, |s, _| s.shutdown());
        if !ephemeral
            && factory.capabilities().delete_session
            && let Some(id) = id
        {
            cx.background_spawn(async move {
                let _ = factory.delete_session(&settings, &cwd, &id);
            })
            .detach();
        }
    }

    fn deliver_notification(&self, notification: FlowNotification, cx: &mut Context<Self>) {
        let (title, body, kind) = localize_notification(&notification, &self.snapshot);
        let flux_notif = match kind {
            NotificationSeverity::Error => Notification::error(title.clone()),
            NotificationSeverity::Warning => Notification::warning(title.clone()),
            NotificationSeverity::Info => Notification::info(title.clone()),
        }
        .body(body.clone())
        .group(NotificationGroup::Flows)
        .action(tr("Open"), crate::flows::view::Open);

        if let Some(window) = cx
            .active_window()
            .into_iter()
            .chain(cx.windows())
            .find_map(|w| w.downcast::<Workspace>())
        {
            let _ = window.update(cx, |workspace, _, cx| {
                workspace.notify(flux_notif, cx);
            });
        }

        if notification.send_to_remote {
            let notice = FlowNotice {
                kind: map_notice_kind(notification.kind),
                flow_id: notification.flow_id.map(|id| id.0),
                title,
                body,
                digest_id: notification.metadata.get("digest_id").cloned(),
            };
            plugin_auto::broadcast(AutomationEvent::Notice(notice));
        }
    }

    fn shutdown_on_quit(&mut self, cx: &mut Context<Self>) {
        for (_, mut active) in self.active_agent_runs.drain() {
            active.session.update(cx, |s, _| s.shutdown());
            if let Some(reply) = active.reply.take() {
                let _ = reply.send(Err("Flux is shutting down.".into()));
            }
        }
        for (_, session) in self.live_sessions.drain() {
            session.update(cx, |s, _| s.shutdown());
        }
        self.completed_sessions.clear();
        self.mutation_tx = None;
        self._mutation_pump = None;
        crate::app::power::set_awake("flux.flows", AwakeMode::Off, cx);
        if let Some(service) = self.service.take() {
            // Drop FlowService off the UI thread so quit never stalls.
            std::thread::Builder::new()
                .name("flux-flow-quit".into())
                .spawn(move || drop(service))
                .ok();
        }
    }

    // --- Plugin API 0.8 (`automation` WIT interface) ---

    fn handle_plugin_call(
        &mut self,
        plugin: &str,
        call: AutomationCall,
        reply: Option<Sender<AutomationReply>>,
        cx: &mut Context<Self>,
    ) {
        // A private approval delivered to the plugin is its own to resolve (API 0.9).
        let own_private_approval = matches!(
            &call,
            AutomationCall::ResolveApproval { approval_id, .. }
                if plugin_auto::may_resolve_private_approval(plugin, approval_id)
        );
        let is_control_call = !matches!(call, AutomationCall::Emit(_)) && !own_private_approval;
        if is_control_call && !plugin_has_automations_permission(plugin, cx) {
            if let Some(reply) = reply {
                let _ = reply.send(AutomationReply::Failed(format!(
                    "Plugin \"{plugin}\" does not hold the automations permission."
                )));
            }
            return;
        }
        match call {
            AutomationCall::Emit(trigger) => {
                if let Some(service) = &self.service {
                    let rate_limited = trigger.rate_limited;
                    let event = to_flow_event(*trigger);
                    if rate_limited {
                        service.post_rate_limited_event(event);
                    } else {
                        service.post_event(event);
                    }
                }
            }
            AutomationCall::Watch(true) => {
                for event in watcher_replay_events(&self.snapshot) {
                    plugin_auto::send_to(plugin, event);
                }
            }
            AutomationCall::Watch(false) => {}
            AutomationCall::Status => {
                if let Some(reply) = reply {
                    let _ =
                        reply.send(AutomationReply::Status(build_engine_status(&self.snapshot)));
                }
            }
            AutomationCall::SetFlowEnabled { flow_id, enabled } => {
                let id = FlowId::new(flow_id);
                if enabled
                    && let Some(flow) = self.snapshot.flows.iter().find(|f| f.id == id)
                    && flow_uses_full_autonomy(flow)
                {
                    let notice = FlowNotice {
                        kind: PluginNoticeKind::Paused,
                        flow_id: Some(flow.id.0.clone()),
                        title: tr("Full Autonomy requires Flux").to_string(),
                        body: trf(
                            "Flow “{0}” uses Full Autonomy and can only be enabled inside Flux.",
                            &[&flow.name],
                        ),
                        digest_id: None,
                    };
                    plugin_auto::broadcast(AutomationEvent::Notice(notice));
                    plugin_auto::broadcast(AutomationEvent::Changed);
                    return;
                }
                self.set_flow_enabled(id, enabled, cx);
            }
            AutomationCall::SetKillSwitch(active) => {
                self.set_kill_switch(active, cx);
            }
            AutomationCall::ResolveApproval {
                approval_id,
                action,
            } => {
                let resolution = match action {
                    ApprovalAction::Approve => ApprovalResolution::Approve,
                    ApprovalAction::Edit(edited_text) => {
                        ApprovalResolution::ApproveEdited { edited_text }
                    }
                    ApprovalAction::Reject => ApprovalResolution::Reject,
                };
                self.resolve_approval(approval_id, resolution, cx);
            }
            AutomationCall::ProcessDigest(digest_id) => {
                self.process_digest(digest_id, cx);
            }
            AutomationCall::DismissDigest(digest_id) => {
                self.dismiss_digest(digest_id, cx);
            }
        }
    }
}

// --- Public module entry points ---

/// Initializes the app-wide [`FlowsModel`] entity and launches `flux-flow` in the background.
pub(crate) fn init(cx: &mut App) {
    let model = cx.new(|cx: &mut Context<FlowsModel>| {
        let storage_dir = flows_storage_dir();
        let mirrors = FlowHostMirrors::new();
        let (ui_tx, mut ui_rx) = unbounded::<HostUiCommand>();

        let ui_pump = cx.spawn(async move |this, cx| {
            while let Some(cmd) = ui_rx.next().await {
                if this
                    .update(cx, |this, cx| this.handle_ui_command(cmd, cx))
                    .is_err()
                {
                    break;
                }
            }
        });

        let mut observers = vec![
            cx.observe_global::<Settings>(|this, cx| this.sync_all_mirrors(true, cx)),
            cx.observe_global::<ReadyAgents>(|this, cx| this.sync_all_mirrors(true, cx)),
            cx.observe_global::<LatestLimits>(|this, cx| this.sync_all_mirrors(true, cx)),
        ];
        if let Some(guard) = region_guard::global(cx) {
            observers.push(cx.observe(&guard, |this, _, cx| this.sync_all_mirrors(true, cx)));
        }

        let quit = cx.on_app_quit(|this, cx| {
            this.shutdown_on_quit(cx);
            async {}
        });

        let mut target_changes = plugin_auto::subscribe_targets();
        let targets_pump = cx.spawn(async move |this, cx| {
            while target_changes.next().await.is_some() {
                let alive = this
                    .update(cx, |this, cx| {
                        this.targets_gen = this.targets_gen.wrapping_add(1);
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });

        let mut model = FlowsModel {
            service: None,
            mirrors: mirrors.clone(),
            snapshot: FlowsModel::empty_snapshot(),
            recent_runs: Vec::new(),
            dry_runs: HashMap::new(),
            dry_run_busy: HashSet::new(),
            live_traces: HashMap::new(),
            run_io_cache: VecDeque::new(),
            last_error: None,
            ready: false,
            mutation_gen: 0,
            applied_mutation_gen: 0,
            mutation_tx: None,
            _mutation_pump: None,
            plugin_stores: Vec::new(),
            plugin_entries: Vec::new(),
            plugin_entries_gen: 0,
            live_sessions: HashMap::new(),
            completed_sessions: VecDeque::new(),
            active_agent_runs: HashMap::new(),
            private_approvals: HashMap::new(),
            targets_gen: 0,
            _targets_pump: targets_pump,
            _ui_pump: ui_pump,
            _trace_pump: None,
            _startup: None,
            _observers: observers,
            _quit: quit,
        };
        model.sync_all_mirrors(false, cx);

        let bg_dir = storage_dir.clone();
        let bg_mirrors = mirrors;
        let start_task = cx.background_spawn(async move {
            let storage = FlowStorage::new(bg_dir.clone());
            let host = build_host_services(bg_dir, bg_mirrors, ui_tx);
            let engine = Arc::new(FlowEngine::open(storage, host, EngineConfig::default())?);
            let trace_rx = engine.subscribe_trace();
            let snapshot = engine.snapshot();
            let subs = engine.active_trigger_subscriptions();
            let runs = engine.run_log(MAX_CACHED_RUNS).unwrap_or_default();
            let service = FlowService::start(engine)?;
            Ok::<_, String>((service, snapshot, runs, subs, trace_rx))
        });

        model._startup = Some(cx.spawn(async move |this, cx| {
            let outcome = start_task.await;
            let _ = this.update(cx, |this, cx| match outcome {
                Ok((service, snapshot, runs, subs, trace_rx)) => {
                    this.attach_service(service, snapshot, runs, subs, trace_rx, cx);
                }
                Err(err) => {
                    log::error!("Failed to start flux-flow service: {err}");
                    this.last_error = Some(err);
                    cx.notify();
                }
            });
        }));

        model
    });

    cx.set_global(GlobalFlows(model.clone()));

    // Keep tool_writes mirror and cached plugin entries fresh as PluginStores load/reload plugins
    // without touching `cx.windows()` (which skips the active window during GPUI event dispatch).
    cx.observe_new(
        move |_: &mut PluginStore, _, cx: &mut Context<PluginStore>| {
            let store = cx.entity();
            let weak_store = store.downgrade();
            model.update(cx, |this, cx| {
                this.plugin_stores.push(weak_store);
                cx.subscribe(&store, |this, _, _: &PluginStoreEvent, cx| {
                    this.sync_tool_writes_mirror(cx);
                })
                .detach();
                let weak_model = cx.weak_entity();
                cx.defer(move |cx| {
                    let _ = weak_model.update(cx, |this, cx| this.sync_tool_writes_mirror(cx));
                });
            });
        },
    )
    .detach();
}

pub(crate) fn global(cx: &App) -> Option<Entity<FlowsModel>> {
    cx.try_global::<GlobalFlows>().map(|g| g.0.clone())
}

/// Called by [`crate::app::power`] when AC/battery or macOS thermal state changes.
pub(crate) fn on_power_or_thermal_changed(cx: &mut App) {
    if let Some(model) = global(cx)
        && let Some(service) = &model.read(cx).service
    {
        service.wake();
    }
}

/// Entry point for `HostCall::Automation` from both `PluginStore` and `PluginServices`.
pub(crate) fn handle_plugin_call(
    plugin: &str,
    call: AutomationCall,
    reply: Option<Sender<AutomationReply>>,
    cx: &mut App,
) {
    let Some(model) = global(cx) else {
        if let Some(reply) = reply {
            let _ = reply.send(AutomationReply::Failed("Automations are not ready".into()));
        }
        return;
    };
    model.update(cx, |this, cx| {
        this.handle_plugin_call(plugin, call, reply, cx)
    });
}

pub(crate) fn pending_approvals_count(cx: &App) -> usize {
    global(cx).map_or(0, |m| {
        let snap = &m.read(cx).snapshot;
        snap.pending_approvals.len() + snap.private_approvals.len()
    })
}

pub(crate) fn active_runs_count(cx: &App) -> usize {
    global(cx).map_or(0, |m| m.read(cx).snapshot.active_runs)
}

pub(crate) fn is_kill_switch_active(cx: &App) -> bool {
    global(cx).is_some_and(|m| m.read(cx).snapshot.kill_switch)
}

pub(crate) fn has_paused_queue(cx: &App) -> bool {
    global(cx).is_some_and(|m| !m.read(cx).snapshot.paused_queue.is_empty())
}

/// Opens an agent step's conversation in an editor tab of the active Workspace window (the
/// step chat's «Open in a tab»). Call it outside the window's own event: it updates the window.
pub(crate) fn open_session_tab(session: Entity<ClaudeSession>, cx: &mut App) {
    let Some(window) = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>())
    else {
        return;
    };
    let _ = window.update(cx, |workspace, window, cx| {
        workspace.open_flow_session_tab(session, window, cx);
    });
}

/// The conversation "Chat ↗" shows for an agent step: its session while it is live or recent,
/// otherwise one read from the agent's own history in the step's folder — read-only, and its
/// backend never starts. `None`: nothing can be shown (no folder recorded, or no such agent).
pub(crate) fn step_session(
    step: &flux_flow::AgentStepSession,
    cx: &mut App,
) -> Option<Entity<ClaudeSession>> {
    if let Some(session) =
        global(cx).and_then(|m| m.read(cx).live_session(&step.agent_id, &step.session_id))
    {
        return Some(session);
    }
    let cwd = step.cwd.clone()?;
    let factory = crate::base::agent_registry::factory(&step.agent_id, cx)?;
    let options = SessionStartOptions {
        cwd,
        session_id: Some(step.session_id.clone()),
        resume: true,
        settings: crate::base::agent_registry::agent_settings(&step.agent_id, cx),
        ..SessionStartOptions::default()
    };
    Some(cx.new(|cx| ClaudeSession::flow_history(factory, options, cx)))
}

// --- Helpers & conversions ---

fn flows_storage_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FLUX_FLOWS_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return std::env::temp_dir().join(format!("flux-scenario-flows-{}", std::process::id()));
    }
    let home = flux_platform::paths::home().unwrap_or_else(std::env::temp_dir);
    flux_platform::paths::support_dir_in(&home).join("flows")
}

fn sync_plugin_subscriptions(subs: &[flux_flow::TriggerSubscription], cx: &mut App) {
    let mut by_plugin: HashMap<String, Vec<TriggerSub>> = HashMap::new();
    for sub in subs {
        by_plugin
            .entry(sub.plugin_id.clone())
            .or_default()
            .push(TriggerSub {
                trigger_id: sub.trigger_id.clone(),
                settings: sub.settings.to_string(),
            });
    }
    let trigger_plugins: Vec<String> = by_plugin.keys().cloned().collect();
    plugin_auto::set_subscriptions(by_plugin);

    // Ensure every service-role trigger source (e.g. `flux.fluxgram`) is started even if Flux
    // currently has only the Start Screen open.
    for plugin_id in trigger_plugins {
        let _ = crate::plugins::plugin_services::ensure_started(&plugin_id, cx);
    }
}

pub(crate) fn find_plugin_store_for_cwd(
    cwd: &std::path::Path,
    cx: &App,
) -> Option<WeakEntity<PluginStore>> {
    let mut fallback = None;
    for window in cx.active_window().into_iter().chain(cx.windows()) {
        if let Some(window) = window.downcast::<Workspace>()
            && let Ok(workspace) = window.read(cx)
        {
            if workspace.root() == Some(cwd) {
                return Some(workspace.plugins.downgrade());
            }
            if fallback.is_none() {
                fallback = Some(workspace.plugins.downgrade());
            }
        }
    }
    fallback
}

fn last_turn_assistant_text(model: &flux_agent::Session) -> String {
    let start = model
        .entries
        .iter()
        .rposition(|e| matches!(e.kind, EntryKind::User(_)))
        .map_or(0, |idx| idx + 1);
    let mut parts = Vec::new();
    for entry in &model.entries[start..] {
        if let EntryKind::Text { text, .. } = &entry.kind
            && !text.trim().is_empty()
        {
            parts.push(text.trim());
        }
    }
    parts.join("\n\n")
}

/// Extracts the most specific error message from an errored turn (`TurnSummary::errors`, then any
/// error text emitted by the agent, then a fallback).
fn last_turn_error(model: &flux_agent::Session, assistant_text: &str) -> String {
    let start = model
        .entries
        .iter()
        .rposition(|e| matches!(e.kind, EntryKind::User(_)))
        .map_or(0, |idx| idx + 1);
    for entry in model.entries[start..].iter().rev() {
        if let EntryKind::TurnEnd(summary) = &entry.kind {
            let errs: Vec<&str> = summary
                .errors
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if !errs.is_empty() {
                return errs.join("\n");
            }
        }
    }
    let trimmed = assistant_text.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    "Agent turn ended with an error.".into()
}

/// Extracts the most useful exit diagnostic from a terminated agent session (captured stderr lines
/// first, then non-zero exit code, then a generic fallback).
fn last_exit_error(model: &flux_agent::Session) -> String {
    for entry in model.entries.iter().rev() {
        if let EntryKind::Notice(Notice::Exited { stderr, code }) = &entry.kind {
            let lines: Vec<&str> = stderr
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if !lines.is_empty() {
                let tail = &lines[lines.len().saturating_sub(4)..];
                return tail.join("\n");
            }
            if let Some(code) = code
                && *code != 0
            {
                return format!("Agent process exited with code {code}.");
            }
            break;
        }
    }
    match &model.status {
        Status::Exited { code: Some(code) } if *code != 0 => {
            format!("Agent process exited with code {code}.")
        }
        _ => "Agent process exited before completing the turn.".into(),
    }
}

/// Counts assistant reasoning/tool rounds in the current turn (used for `max_turns` enforcement
/// and reporting accurate `turns_used`).
fn compute_session_activity(session: &ClaudeSession) -> (bool, String, Option<String>) {
    let session_id = session.cli_id().map(str::to_string);
    let (working, label) = match &session.model().status {
        Status::Working { activity, .. } => {
            let text = match activity {
                Activity::Requesting => tr("Starting…").to_string(),
                Activity::Thinking { .. } => tr("Thinking…").to_string(),
                Activity::Responding => tr("Writing reply…").to_string(),
                Activity::Tool(tool) => tool.clone(),
                Activity::Compacting => tr("Compacting context…").to_string(),
                Activity::Retrying { .. } => tr("Retrying…").to_string(),
            };
            (true, text)
        }
        Status::Starting => (true, tr("Starting…").to_string()),
        Status::WaitingForUser => (true, tr("Waiting approval").to_string()),
        _ => (false, tr("Completed").to_string()),
    };
    (working, label, session_id)
}

fn count_turn_rounds(model: &flux_agent::Session) -> u32 {
    let start = model
        .entries
        .iter()
        .rposition(|e| matches!(e.kind, EntryKind::User(_)))
        .map_or(0, |idx| idx + 1);
    let mut rounds: u32 = 0;
    let mut saw_tool_since_text = true;
    for entry in &model.entries[start..] {
        match &entry.kind {
            EntryKind::Tool(_) => {
                if !saw_tool_since_text {
                    rounds = rounds.saturating_add(1);
                } else if rounds == 0 {
                    rounds = 1;
                }
                saw_tool_since_text = true;
            }
            EntryKind::Text { text, .. } if !text.trim().is_empty() && saw_tool_since_text => {
                rounds = rounds.saturating_add(1);
                saw_tool_since_text = false;
            }
            _ => {}
        }
    }
    rounds
}

/// Defense-in-depth check that `plugin` declares `permissions.automations = true`.
fn plugin_has_automations_permission(plugin: &str, cx: &App) -> bool {
    if let Some(entry) = crate::plugins::plugin_services::service_entry(plugin, cx) {
        return entry.manifest.permissions.automations;
    }
    for window in cx.windows() {
        if let Some(window) = window.downcast::<Workspace>()
            && let Ok(workspace) = window.read(cx)
            && let Some(state) = workspace.plugins.read(cx).plugin(plugin)
        {
            return state.entry.manifest.permissions.automations;
        }
    }
    false
}

/// Returns `true` if `flow` contains any node configured for `ApprovalMode::FullAutonomy`.
fn flow_uses_full_autonomy(flow: &Flow) -> bool {
    flow.nodes.iter().any(|node| match &node.kind {
        NodeKind::Approval(cfg) => cfg.mode == ApprovalMode::FullAutonomy,
        NodeKind::PluginAction(cfg) => cfg.approval == ApprovalMode::FullAutonomy,
        _ => false,
    })
}

fn to_flow_event(trigger: EmittedTrigger) -> TriggerEvent {
    TriggerEvent {
        event_id: trigger.event_id,
        plugin_id: trigger.plugin_id,
        trigger_id: trigger.trigger_id,
        created_at_unix: trigger.created_at_unix,
        source: match trigger.source {
            TriggerSource::Author => EventSource::Author,
            TriggerSource::OtherPerson => EventSource::OtherPerson,
            TriggerSource::System => EventSource::System,
        },
        is_self_echo: trigger.self_echo,
        origin_target: trigger.origin_target,
        label: trigger.label,
        payload: trigger.payload,
        scope: match trigger.scope {
            plugin_auto::EventScope::Open => EventScope::Open,
            plugin_auto::EventScope::Bound => EventScope::Bound,
            plugin_auto::EventScope::Private => EventScope::Private,
        },
        attachments: trigger
            .attachments
            .into_iter()
            .map(|att| MediaAttachment {
                media_type: att.media_type,
                data: att.data,
                caption: att.caption,
            })
            .collect(),
    }
}

/// The targets `flow` binds, by plugin (API 0.9): the grants of its tool calls. A plugin's
/// trigger target fields come from its manifest (`target-field`), running or not.
pub(crate) fn flow_grants(
    flow: &Flow,
    cx: &App,
) -> std::collections::BTreeMap<String, Vec<String>> {
    let mut plugins: Vec<&str> = flow
        .nodes
        .iter()
        .filter_map(|node| match &node.kind {
            NodeKind::Trigger(cfg) => Some(cfg.plugin_id.as_str()),
            NodeKind::PluginAction(cfg) => Some(cfg.plugin_id.as_str()),
            _ => None,
        })
        .collect();
    plugins.sort_unstable();
    plugins.dedup();
    let mut grants = std::collections::BTreeMap::new();
    for plugin in plugins {
        let fields: Vec<String> = plugin_entry(plugin, cx)
            .map(|entry| {
                entry
                    .manifest
                    .triggers
                    .iter()
                    .filter_map(|t| t.target_field.clone())
                    .collect()
            })
            .unwrap_or_default();
        let fields: Vec<&str> = fields.iter().map(String::as_str).collect();
        let bound = flow.bound_targets(plugin, &fields);
        if !bound.is_empty() {
            grants.insert(plugin.to_string(), bound);
        }
    }
    grants
}

/// Settles `flow.private_targets` (and so `flow.private`) when it is saved (API 0.9): the ids the
/// window marked, plus the saved version's (an edit or the builder's rewrite never drops privacy by
/// leaving the list out), plus every bound target its plugin offers as private right now — then
/// only those still bound somewhere in the flow are kept.
fn keep_private_targets(existing: Option<&Flow>, flow: &mut Flow, cx: &App) {
    let offered_private: Vec<String> = flow_grants(flow, cx)
        .iter()
        .flat_map(|(plugin, targets)| {
            plugin_auto::targets_for(plugin)
                .into_iter()
                .filter(|t| t.private && targets.contains(&t.id))
                .map(|t| t.id)
        })
        .collect();
    merge_private_targets(existing, flow, offered_private);
}

/// [`keep_private_targets`] without the plugins: `offered_private` are the bound ids their
/// plugins offer as private.
fn merge_private_targets(existing: Option<&Flow>, flow: &mut Flow, offered_private: Vec<String>) {
    let saved = existing
        .map(|old| old.private_targets.clone())
        .unwrap_or_default();
    for id in saved.into_iter().chain(offered_private) {
        if !flow.private_targets.contains(&id) {
            flow.private_targets.push(id);
        }
    }
    flow.sync_private_targets();
}

/// A plugin's entry: its running service's, else a window's.
fn plugin_entry(plugin: &str, cx: &App) -> Option<Arc<PluginEntry>> {
    crate::plugins::plugin_services::service_entry(plugin, cx).or_else(|| {
        crate::plugins::tools::window_running(plugin, cx)
            .and_then(|store| store.upgrade())
            .and_then(|store| store.read(cx).plugin(plugin).map(|p| p.entry.clone()))
    })
}

/// Whether the running plugin is built for API 0.9 or later: older ones can't resolve a private
/// approval.
fn plugin_takes_private_approvals(plugin: &str, cx: &App) -> bool {
    plugin_entry(plugin, cx).is_some_and(|entry| entry.manifest.supports_chat_automations())
}

/// Sends an event to the plugin's service, or to a window's instance when it has none.
fn send_to_plugin(plugin: &str, event: PluginEvent, cx: &App) -> bool {
    if crate::plugins::plugin_services::send_to(plugin, event.clone(), cx) {
        return true;
    }
    let Some(store) = crate::plugins::tools::window_running(plugin, cx).and_then(|s| s.upgrade())
    else {
        return false;
    };
    store.read(cx).send_to(plugin, event);
    true
}

/// A plugin's service started (again): it gets the private approvals that wait for it.
pub(crate) fn service_started(plugin: &str, cx: &mut App) {
    if let Some(model) = global(cx) {
        model.update(cx, |model, cx| {
            model.redeliver_private_approvals(plugin, cx)
        });
    }
}

fn flow_name_of<'a>(snapshot: &'a EngineSnapshot, flow_id: &'a FlowId) -> &'a str {
    snapshot
        .flows
        .iter()
        .find(|f| &f.id == flow_id)
        .map_or(flow_id.as_str(), |f| f.name.as_str())
}

fn to_plugin_approval(approval: &ApprovalSummary, snapshot: &EngineSnapshot) -> ApprovalItem {
    ApprovalItem {
        id: approval.approval_id.clone(),
        flow_id: approval.flow_id.0.clone(),
        flow_name: flow_name_of(snapshot, &approval.flow_id).to_string(),
        run_id: approval.run_id.0.clone(),
        title: approval.title.clone(),
        target: approval.target.clone(),
        draft_text: approval.draft_text.clone(),
        allow_edit: approval.allow_edit,
        tainted: approval.tainted,
        created_at_unix: approval.created_at_unix,
        expires_at_unix: approval.expires_at_unix,
    }
}

/// Anonymized reminder sent to remote watchers (`flux.remote`) when one or more hidden-chat
/// approvals are waiting: carries no draft text, chat title, handle, or flow id.
///
/// Uses `NoticeKind::Paused` so existing `Flux Remote` builds post it directly in «General»
/// (`NoticeKind::ApprovalNeeded` is suppressed there to avoid duplicating interactive cards).
fn private_approval_notice(count: usize) -> FlowNotice {
    FlowNotice {
        kind: PluginNoticeKind::Paused,
        flow_id: None,
        title: private_approval_title(count),
        body: tr(
            "Open the hidden chat in FluxGram after entering your passphrase to send or reject.",
        )
        .to_string(),
        digest_id: None,
    }
}

/// Shared localized title for anonymized hidden-chat approval indicators in Pulse and remote bot.
pub(crate) fn private_approval_title(count: usize) -> String {
    if count <= 1 {
        tr("Approval waiting in a hidden chat").to_string()
    } else {
        trn(
            count,
            "{n} approval waiting in hidden chats",
            "{n} approvals waiting in hidden chats",
        )
    }
}

/// Events replayed to an automation watcher when it attaches (`Watch(true)`) or when persisted
/// approvals finish loading: every non-private approval card, plus a single anonymized reminder
/// if any hidden-chat approvals are waiting.
fn watcher_replay_events(snapshot: &EngineSnapshot) -> Vec<AutomationEvent> {
    let mut events: Vec<AutomationEvent> = snapshot
        .pending_approvals
        .iter()
        .map(|approval| AutomationEvent::Approval(to_plugin_approval(approval, snapshot)))
        .collect();
    if !snapshot.private_approvals.is_empty() {
        events.push(AutomationEvent::Notice(private_approval_notice(
            snapshot.private_approvals.len(),
        )));
    }
    events
}

fn build_engine_status(snapshot: &EngineSnapshot) -> EngineStatus {
    let flows = snapshot
        .flows
        .iter()
        .map(|flow| {
            let active_runs = snapshot
                .active_flow_ids
                .iter()
                .filter(|id| *id == &flow.id)
                .count() as u32;
            let pending_approvals = snapshot
                .pending_approvals
                .iter()
                .filter(|a| a.flow_id == flow.id)
                .count() as u32;
            let digest_count = snapshot
                .digest
                .iter()
                .filter(|d| d.flow_id == flow.id)
                .count() as u32;
            let paused_item = snapshot.paused_queue.iter().find(|q| q.flow_id == flow.id);
            FlowInfo {
                id: flow.id.0.clone(),
                name: flow.name.clone(),
                description: flow.description.clone(),
                enabled: flow.enabled,
                paused: paused_item.is_some(),
                pause_reason: paused_item.map(|q| pause_reason_label(&q.reason)),
                active_runs,
                pending_approvals,
                digest_count,
            }
        })
        .collect();
    let pending_approvals = snapshot
        .pending_approvals
        .iter()
        .map(|a| to_plugin_approval(a, snapshot))
        .collect();
    let digest = snapshot
        .digest
        .iter()
        .map(|d| DigestItem {
            id: d.digest_id.clone(),
            flow_id: d.flow_id.0.clone(),
            flow_name: flow_name_of(snapshot, &d.flow_id).to_string(),
            label: d.event.label.clone(),
            reason: digest_reason_label(&d.reason).to_string(),
            count: d.coalesced_count,
            added_at_unix: d.added_at_unix,
        })
        .collect();
    EngineStatus {
        kill_switch: snapshot.kill_switch,
        flows,
        pending_approvals,
        digest,
    }
}

pub(crate) fn pause_reason_label(reason: &PauseReason) -> String {
    match reason {
        PauseReason::QuotaExhausted { .. } => tr("Quota reserve reached").to_string(),
        PauseReason::RegionBlocked { country: Some(c) } => trf("Blocked in {0}", &[&c.as_str()]),
        PauseReason::RegionBlocked { country: None } => tr("Blocked by country check").to_string(),
        PauseReason::RegionChecking => tr("Checking country…").to_string(),
        PauseReason::NoReadyAgent => tr("No ready agent").to_string(),
        PauseReason::OnBattery => tr("Waiting for power adapter").to_string(),
        PauseReason::ThermalThrottling => tr("Paused while Mac cools down").to_string(),
        PauseReason::LowDiskSpace { .. } => tr("Low disk space").to_string(),
        PauseReason::ConcurrencyLimit { .. } => {
            tr("Waiting for an active run to finish").to_string()
        }
        PauseReason::ContextBusy => tr("Another run is active for this target").to_string(),
        PauseReason::CooldownActive { .. } => tr("Cooldown active").to_string(),
        PauseReason::QuietHours { .. } => tr("Quiet hours").to_string(),
    }
}

pub(crate) fn digest_reason_label(reason: &DigestReason) -> &'static str {
    match reason {
        DigestReason::WhileFluxClosed => tr("While Flux was closed"),
        DigestReason::ExpiredWhilePaused => tr("Expired during pause"),
        DigestReason::QueueOverflow => tr("Queue overflow"),
        DigestReason::ApprovalExpired => tr("Approval expired"),
        DigestReason::InterruptedByCrash => tr("Interrupted before restart"),
    }
}

enum NotificationSeverity {
    Info,
    Warning,
    Error,
}

fn localize_notification(
    n: &FlowNotification,
    snapshot: &EngineSnapshot,
) -> (String, String, NotificationSeverity) {
    let flow_name = n
        .flow_id
        .as_ref()
        .map(|id| flow_name_of(snapshot, id).to_string())
        .unwrap_or_default();
    match n.kind {
        FlowNoticeKind::ApprovalNeeded => (
            tr("Approval needed").to_string(),
            if flow_name.is_empty() {
                n.body.clone()
            } else {
                trf(
                    "Flow “{0}” drafted a reply awaiting your confirmation.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Info,
        ),
        FlowNoticeKind::QuotaPaused => (
            tr("Automation paused: quota reserve").to_string(),
            if flow_name.is_empty() {
                tr("Waiting for agent quota to reset.").to_string()
            } else {
                trf(
                    "Flow “{0}” is waiting for agent quota to reset.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Warning,
        ),
        FlowNoticeKind::RegionBlocked => (
            tr("Automation paused: country check").to_string(),
            if flow_name.is_empty() {
                tr("Agents are blocked in the current country.").to_string()
            } else {
                trf(
                    "Flow “{0}” is paused while agents are blocked by the country check.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Warning,
        ),
        FlowNoticeKind::ResourcePaused => (
            tr("Automation paused").to_string(),
            if flow_name.is_empty() {
                n.body.clone()
            } else {
                trf(
                    "Flow “{0}” is paused waiting for system resources.",
                    &[&flow_name],
                )
            },
            NotificationSeverity::Info,
        ),
        FlowNoticeKind::DigestReady => {
            let label = n.metadata.get("label").map(String::as_str).unwrap_or("");
            let body = if label.is_empty() {
                tr("New items were added to the “While Flux was closed” digest.").to_string()
            } else {
                trf(
                    "“{0}” was added to the digest for manual review.",
                    &[&label],
                )
            };
            (
                tr("While Flux was closed").to_string(),
                body,
                NotificationSeverity::Info,
            )
        }
        FlowNoticeKind::KillSwitch => (
            tr("All automations stopped").to_string(),
            tr("Active runs were cancelled and queue draining is paused.").to_string(),
            NotificationSeverity::Warning,
        ),
        FlowNoticeKind::FlowError => (
            if flow_name.is_empty() {
                tr("Automation failed").to_string()
            } else {
                trf("Flow “{0}” failed", &[&flow_name])
            },
            n.body.clone(),
            NotificationSeverity::Error,
        ),
        FlowNoticeKind::FlowInfo => (n.title.clone(), n.body.clone(), NotificationSeverity::Info),
    }
}

fn map_notice_kind(kind: FlowNoticeKind) -> PluginNoticeKind {
    match kind {
        FlowNoticeKind::ApprovalNeeded => PluginNoticeKind::ApprovalNeeded,
        FlowNoticeKind::QuotaPaused
        | FlowNoticeKind::RegionBlocked
        | FlowNoticeKind::ResourcePaused => PluginNoticeKind::Paused,
        FlowNoticeKind::DigestReady => PluginNoticeKind::DigestReady,
        FlowNoticeKind::KillSwitch => PluginNoticeKind::KillSwitch,
        FlowNoticeKind::FlowError => PluginNoticeKind::RunFailed,
        FlowNoticeKind::FlowInfo => PluginNoticeKind::Resumed,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn flow(chat_filter: &[&str], action_chat: &str) -> Flow {
        serde_json::from_value(serde_json::json!({
            "id": "f",
            "name": "f",
            "nodes": [
                { "id": "t", "title": "t", "kind": { "type": "trigger",
                    "plugin_id": "flux.fluxgram", "trigger_id": "new-message",
                    "settings": { "filter": { "chat": chat_filter } } } },
                { "id": "a", "title": "a", "kind": { "type": "plugin_action",
                    "plugin_id": "flux.fluxgram", "tool_name": "send_message",
                    "arguments_template": { "chat": action_chat, "text": "hi" },
                    "write": true, "target_arg_field": "chat" } }
            ]
        }))
        .unwrap()
    }

    #[test]
    fn private_targets_survive_a_rewrite_that_still_binds_them() {
        let mut saved = flow(&["hidden:a"], "{{trigger.chat}}");
        saved.private_targets = vec!["hidden:a".into()];
        saved.private = true;

        // The builder's rewrite leaves the list out but still binds the handle.
        let mut rewrite = flow(&["hidden:a", "1:-100"], "{{trigger.chat}}");
        merge_private_targets(Some(&saved), &mut rewrite, Vec::new());
        assert_eq!(rewrite.private_targets, ["hidden:a"]);
        assert!(rewrite.private);

        // Unbound everywhere: the flow is no longer private.
        let mut unbound = flow(&["1:-100"], "{{trigger.chat}}");
        merge_private_targets(Some(&saved), &mut unbound, Vec::new());
        assert!(unbound.private_targets.is_empty());
        assert!(!unbound.private);

        // Still bound by an action's literal target only.
        let mut by_action = flow(&["1:-100"], "hidden:a");
        merge_private_targets(Some(&saved), &mut by_action, Vec::new());
        assert!(by_action.private);

        // A bound target its plugin offers as private makes a new flow private.
        let mut fresh = flow(&["hidden:b"], "{{trigger.chat}}");
        merge_private_targets(None, &mut fresh, vec!["hidden:b".into()]);
        assert_eq!(fresh.private_targets, ["hidden:b"]);
        assert!(fresh.private);
    }

    #[test]
    fn watcher_replay_emits_pending_cards_and_masked_hidden_notice() {
        let mut snap = FlowsModel::empty_snapshot();
        snap.flows.push(flow(&["1:-100"], "{{trigger.chat}}"));
        snap.pending_approvals.push(ApprovalSummary {
            approval_id: "appr-open".into(),
            run_id: RunId::new("run-1"),
            flow_id: FlowId::from("f"),
            node_id: NodeId::from("a"),
            title: "Reply".into(),
            channel: "Telegram".into(),
            target: Some("1:-100".into()),
            draft_text: "Public draft".into(),
            allow_edit: true,
            reason: "node".into(),
            created_at_unix: 100,
            expires_at_unix: None,
            agent_id: None,
            tainted: false,
            private: false,
            plugin_id: Some("flux.fluxgram".into()),
        });
        snap.private_approvals.push(ApprovalSummary {
            approval_id: "appr-priv".into(),
            run_id: RunId::new("run-2"),
            flow_id: FlowId::from("secret-flow"),
            node_id: NodeId::from("a"),
            title: "Secret Sender".into(),
            channel: "Telegram".into(),
            target: Some("hidden:xyz".into()),
            draft_text: "TOP_SECRET_DRAFT".into(),
            allow_edit: false,
            reason: "node".into(),
            created_at_unix: 101,
            expires_at_unix: None,
            agent_id: None,
            tainted: false,
            private: true,
            plugin_id: Some("flux.fluxgram".into()),
        });

        let events = watcher_replay_events(&snap);
        assert_eq!(events.len(), 2);
        match &events[0] {
            AutomationEvent::Approval(item) => {
                assert_eq!(item.id, "appr-open");
                assert_eq!(item.draft_text, "Public draft");
            }
            other => panic!("expected regular approval first, got {other:?}"),
        }
        match &events[1] {
            AutomationEvent::Notice(notice) => {
                assert_eq!(notice.kind, PluginNoticeKind::Paused);
                assert!(notice.flow_id.is_none());
                assert!(notice.digest_id.is_none());
                assert!(!notice.title.contains("Secret Sender"));
                assert!(!notice.title.contains("TOP_SECRET_DRAFT"));
                assert!(!notice.body.contains("hidden:xyz"));
                assert!(!notice.body.contains("TOP_SECRET_DRAFT"));
            }
            other => panic!("expected masked notice second, got {other:?}"),
        }
    }
}
