use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

#[cfg(feature = "scenario")]
use flux_agent::AgentId;
use flux_agent::{ImageAttachment, ModeRole, SessionStartOptions, UserInput, find_mode_by_role};
#[cfg(feature = "scenario")]
use flux_flow::TriggerEvent;
use flux_flow::{
    AgentRunRequest, AgentRunResult, ApprovalResolution, ApprovalSummary, DryRunOptions,
    DryRunReport, EngineSnapshot, Flow, FlowEngine, FlowId, FlowNotification, FlowService, NodeId,
    ProjectGroup, RegionVerdict, RunId, RunIoSnapshot, RunLogEntry, RunStatus, TraceEvent,
};
use flux_plugin::api::events::Event as PluginEvent;
use flux_plugin::automation::{
    self as plugin_auto, ApprovalAction, AutomationCall, AutomationEvent, AutomationReply,
    AutomationTarget, FlowNotice, NoticeKind as PluginNoticeKind,
};
use flux_plugin::claude_remote::AwakeMode;
use flux_plugin::registry::PluginEntry;
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext as _, Context, Entity};

use crate::agents::ReadyAgents;
use crate::agents::session::{ClaudeSession, FlowSessionPolicy, SessionEvent};
use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::region_guard::{self, Verdict};
use crate::base::settings;
use crate::flows::host::{AgentMirror, HostUiCommand, build_agent_prompt, parse_agent_output};
use crate::flows::model::service::{
    ActiveAgentRun, ActiveNodeActivity, FlowMutation, FlowsModel, LiveFlowTrace, LiveNodeState,
    NotificationSeverity, PrivateApproval, build_engine_status, compute_session_activity,
    count_turn_rounds, find_plugin_store_for_cwd, flow_grants, flow_uses_full_autonomy,
    keep_private_targets, last_exit_error, last_turn_assistant_text, last_turn_error,
    localize_notification, map_notice_kind, plugin_has_automations_permission,
    plugin_takes_private_approvals, private_approval_notice, send_to_plugin,
    sync_plugin_subscriptions, to_flow_event, to_plugin_approval, watcher_replay_events,
};
use crate::flows::templates::synthetic_event_for_flow;
use crate::i18n::{tr, trf};
use crate::workspace::Workspace;

/// Maximum number of recent sanitized run-log entries cached for the Pulse "Runs" tab.
pub(in crate::flows::model::service) const MAX_CACHED_RUNS: usize = 80;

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

impl FlowsModel {
    pub(in crate::flows::model::service) fn empty_snapshot() -> EngineSnapshot {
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

    pub(in crate::flows::model::service) fn attach_service(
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
    pub(in crate::flows::model::service) fn redeliver_private_approvals(
        &mut self,
        plugin: &str,
        cx: &mut Context<Self>,
    ) {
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

    pub(in crate::flows::model::service) fn sync_all_mirrors(
        &mut self,
        wake_if_changed: bool,
        cx: &mut Context<Self>,
    ) {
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

    pub(in crate::flows::model::service) fn sync_tool_writes_mirror(
        &mut self,
        cx: &mut Context<Self>,
    ) {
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

    pub(in crate::flows::model::service) fn handle_ui_command(
        &mut self,
        cmd: HostUiCommand,
        cx: &mut Context<Self>,
    ) {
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

    pub(in crate::flows::model::service) fn shutdown_on_quit(&mut self, cx: &mut Context<Self>) {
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

    pub(in crate::flows::model::service) fn handle_plugin_call(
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
