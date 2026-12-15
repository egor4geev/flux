//! Trigger events, run identifiers, live trace events, dry-run reports, and sanitized log entries.

use std::collections::{BTreeMap, HashMap};
use std::path::PathBuf;

use flux_agent::AgentId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::model::{EdgeId, FlowId, NodeId, WorkKind};

/// Maximum length of a sanitized summary written to `flow-runs.jsonl` (ADR-045).
pub const MAX_LOG_SUMMARY_CHARS: usize = 200;

/// Unique identifier of one workflow execution run.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(transparent)]
pub struct RunId(pub String);

impl RunId {
    pub fn new(id: impl Into<String>) -> Self {
        Self(id.into())
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for RunId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// Who originated the text/content carried by a [`TriggerEvent`].
/// Drives the foreign-text security rule (ADR-045).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventSource {
    /// Originated by the local Flux user themselves (e.g. own task on a board).
    Author,
    /// Contains text written by another person (Telegram chat message, Tracker comment by a colleague).
    /// Taints the entire run: either read-only or every outbound write requires human approval;
    /// autonomous code+push is never allowed.
    OtherPerson,
    /// Internal system trigger (timer, schedule) containing no external untrusted text.
    System,
}

/// Which flows an event may reach (plugin API 0.9, `event-scope`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventScope {
    /// Every enabled flow listening to the trigger (and passing its settings filter).
    #[default]
    Open,
    /// Only flows whose trigger `settings.filter` names the event's `origin_target`.
    Bound,
    /// As [`EventScope::Bound`], and the run is private: no step data, no digest, no
    /// notifications, approvals go to the plugin instead of the Pulse.
    Private,
}

/// An ephemeral RAM-only image attachment carried on a [`TriggerEvent`] (plugin API 0.10, e.g.
/// a Telegram photo or video-note storyboard collage). Never persisted to `flow-state.bin` or
/// `flow-runs.jsonl`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MediaAttachment {
    /// MIME type: `"image/jpeg"`, `"image/png"`, `"image/webp"`, or `"image/gif"`.
    pub media_type: String,
    pub data: Vec<u8>,
    /// Optional short non-sensitive description (e.g. `"Video note storyboard (9 frames, 0:24)"`).
    pub caption: Option<String>,
}

/// An external or internal event fed into the flow engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerEvent {
    /// Globally unique event ID from the plugin/source (used for deduplication).
    pub event_id: String,
    /// Source plugin ID (`"flux.fluxgram"`, `"flux.yandex"`, `"flux.timer"`).
    pub plugin_id: String,
    /// Trigger ID declared by the plugin (`"new_message"`, `"summoned"`, `"board_task"`).
    pub trigger_id: String,
    /// Unix timestamp (seconds) when the event originally occurred.
    pub created_at_unix: u64,
    /// Who authored the event's text (Author vs OtherPerson vs System).
    pub source: EventSource,
    /// True when this event is an echo of Flux's or the user's own outgoing message/comment
    /// (filtered by anti-loop when `trigger.filter_self == true`).
    #[serde(default)]
    pub is_self_echo: bool,
    /// Identifier of the originating chat or task (e.g. `"telegram:-100123"`, `"tracker:FLUX-419"`).
    /// Used both for cooldown/coalescing fallback and for enforcing "autonomous reply only to
    /// the triggering chat or task".
    #[serde(default)]
    pub origin_target: Option<String>,
    /// Short non-sensitive label for UI / sanitized logs (e.g. `"FLUX-419"` or `"chat:-100123"`).
    /// Must NOT contain raw correspondence bodies.
    #[serde(default)]
    pub label: String,
    /// Structured event payload (kept encrypted when persisted, never written plaintext to logs).
    #[serde(default)]
    pub payload: Value,
    /// Which flows it may reach (plugin API 0.9); events from before it are open.
    #[serde(default)]
    pub scope: EventScope,
    /// Ephemeral image attachments carried in RAM only (plugin API 0.10): skipped on disk
    /// serialization so neither `flow-state.bin` nor `flow-runs.jsonl` ever stores raw images.
    #[serde(skip)]
    pub attachments: Vec<MediaAttachment>,
}

/// Terminal or intermediate status of a flow run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunStatus {
    Running,
    WaitingApproval,
    Paused,
    Completed,
    Skipped,
    Rejected,
    Cancelled,
    Failed,
}

/// Why a run or event was paused instead of running immediately.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum PauseReason {
    /// Every candidate agent is at or above its quota reserve (or rejected).
    QuotaExhausted { resets_at_unix: Option<u64> },
    /// Every candidate agent is blocked by the region check (e.g. `RU` or unknown IP).
    RegionBlocked { country: Option<String> },
    /// Country check is still in progress.
    RegionChecking,
    /// No enabled and ready agent is available in the router's candidate list.
    NoReadyAgent,
    /// Laptop is on battery power and the branch performs code work.
    OnBattery,
    /// System thermal state is serious or critical.
    ThermalThrottling,
    /// Free disk space is below the configured minimum for creating a worktree.
    LowDiskSpace {
        available_bytes: u64,
        required_bytes: u64,
    },
    /// Active run cap reached (max 2 flow runs or max 1 code run).
    ConcurrencyLimit { work_kind: WorkKind },
    /// Another run is already active for the same `(flow_id, context_key)` (chat or task).
    ContextBusy,
    /// Per-target cooldown is active while draining a queued event.
    CooldownActive { ends_at_unix: u64 },
    /// Currently inside the node's configured quiet hours.
    QuietHours { ends_at_unix: u64 },
}

/// One sanitized entry in `flow-runs.jsonl` (14-day retention, <= 200-char summary, zero plaintext
/// correspondence).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunLogEntry {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub event_id: String,
    pub started_at_unix: u64,
    pub finished_at_unix: u64,
    pub status: RunStatus,
    pub path: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub step_durations_ms: Vec<(NodeId, u64)>,
    /// Safe summary (<= 200 chars, no chat or comment body text).
    pub summary: String,
    /// Agent that ran during this flow run, if any (for "Chat ↗" inspection).
    #[serde(default)]
    pub agent_id: Option<String>,
    /// Agent session ID produced during this flow run, if any (for "Chat ↗" inspection).
    #[serde(default)]
    pub session_id: Option<String>,
    /// Every agent step of the run in path order, so each node opens its own session ("Chat ↗").
    /// Ids and paths only; entries written before it existed load with none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub agent_steps: Vec<AgentStepSession>,
    /// A private run (plugin API 0.9): its label and status only, no sessions, a generic summary.
    #[serde(default, skip_serializing_if = "is_false")]
    pub private: bool,
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The session one agent step of a run worked in (a [`RunLogEntry`]'s `agent_steps`).
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentStepSession {
    pub node_id: NodeId,
    pub agent_id: String,
    pub session_id: String,
    /// The folder the agent worked in: agents keep their transcripts per working folder, so the
    /// step's history is found by it after its session left memory.
    #[serde(default)]
    pub cwd: Option<PathBuf>,
}

impl RunLogEntry {
    /// The session of the agent step `node_id`, if the run had one there.
    pub fn agent_step(&self, node_id: &NodeId) -> Option<AgentStepSession> {
        self.agent_steps
            .iter()
            .find(|s| &s.node_id == node_id)
            .cloned()
    }

    /// The run's agent steps; an entry from before per-step records gives its single session to
    /// the last agent node of its path (`is_agent`), the step it was taken from.
    pub fn agent_steps_or_legacy(
        &self,
        is_agent: impl Fn(&NodeId) -> bool,
    ) -> Vec<AgentStepSession> {
        if !self.agent_steps.is_empty() {
            return self.agent_steps.clone();
        }
        let (Some(agent_id), Some(session_id)) = (&self.agent_id, &self.session_id) else {
            return Vec::new();
        };
        let Some(node_id) = self.path.iter().rev().find(|id| is_agent(id)) else {
            return Vec::new();
        };
        vec![AgentStepSession {
            node_id: node_id.clone(),
            agent_id: agent_id.clone(),
            session_id: session_id.clone(),
            cwd: None,
        }]
    }
}

/// One entry per run, newest last: a run is logged once per state it ended in (paused, then
/// completed), and the journal shows its latest state at the place of its last record. Agent
/// steps of earlier records the latest one lacks are kept in front of its own.
pub fn latest_run_entries(entries: Vec<RunLogEntry>) -> Vec<RunLogEntry> {
    let mut slots: Vec<Option<RunLogEntry>> = Vec::with_capacity(entries.len());
    let mut index: HashMap<RunId, usize> = HashMap::new();
    for mut entry in entries {
        if let Some(prev_slot) = index.get(&entry.run_id).copied()
            && let Some(prev) = slots[prev_slot].take()
        {
            let mut steps: Vec<AgentStepSession> = prev
                .agent_steps
                .into_iter()
                .filter(|s| !entry.agent_steps.iter().any(|n| n.node_id == s.node_id))
                .collect();
            steps.append(&mut entry.agent_steps);
            entry.agent_steps = steps;
            if entry.session_id.is_none() {
                entry.agent_id = entry.agent_id.or(prev.agent_id);
                entry.session_id = prev.session_id;
            }
        }
        index.insert(entry.run_id.clone(), slots.len());
        slots.push(Some(entry));
    }
    slots.into_iter().flatten().collect()
}

/// Full input/output captured for a single step — held ONLY in RAM (never written to disk).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct StepIoRecord {
    pub node_id: NodeId,
    pub input: Value,
    pub output: Value,
    pub duration_ms: u64,
    pub port_taken: Option<String>,
    pub error: Option<String>,
}

/// In-memory step I/O snapshot of a run for the Inspector's "Data" tab.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RunIoSnapshot {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub dry_run: bool,
    pub steps: Vec<StepIoRecord>,
    /// A private run: its steps keep their nodes, timing and ports, never their data.
    #[serde(default)]
    pub private: bool,
}

/// Summary of an approval card awaiting the user's decision.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ApprovalSummary {
    pub approval_id: String,
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub node_id: NodeId,
    pub title: String,
    pub channel: String,
    pub target: Option<String>,
    pub draft_text: String,
    pub allow_edit: bool,
    pub reason: String,
    pub created_at_unix: u64,
    /// Optional expiration timestamp; expired approvals are swept to avoid firing stale replies.
    #[serde(default)]
    pub expires_at_unix: Option<u64>,
    pub agent_id: Option<String>,
    /// True when the run was tainted by foreign text authored by another person.
    #[serde(default)]
    pub tainted: bool,
    /// A private run's approval (plugin API 0.9): never in the Pulse, the counts, notifications
    /// or remote watchers — Flux delivers it to [`ApprovalSummary::plugin_id`].
    #[serde(default)]
    pub private: bool,
    /// The plugin the approval belongs to: an action block's plugin, otherwise the trigger's.
    #[serde(default)]
    pub plugin_id: Option<String>,
}

/// User's decision on a pending approval card.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "choice", rename_all = "snake_case")]
pub enum ApprovalResolution {
    Approve,
    ApproveEdited { edited_text: String },
    Reject,
}

/// Live trace events streamed from `flux-flow` to the UI / Pulse / `flux.remote`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "event", rename_all = "snake_case")]
pub enum TraceEvent {
    RunStarted {
        run_id: RunId,
        flow_id: FlowId,
        event_id: String,
        dry_run: bool,
        at_unix: u64,
    },
    NodeStarted {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        dry_run: bool,
    },
    NodeFinished {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        duration_ms: u64,
        port: Option<String>,
        dry_run: bool,
    },
    NodePaused {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        dry_run: bool,
    },
    EdgeTraversed {
        run_id: RunId,
        flow_id: FlowId,
        edge_id: EdgeId,
        dry_run: bool,
    },
    AgentSelected {
        run_id: RunId,
        flow_id: FlowId,
        node_id: NodeId,
        agent_id: String,
        dry_run: bool,
    },
    ApprovalRequested {
        approval: ApprovalSummary,
        dry_run: bool,
    },
    ApprovalResolved {
        approval_id: String,
        run_id: RunId,
        flow_id: FlowId,
        approved: bool,
    },
    EventQueued {
        flow_id: FlowId,
        coalesce_key: String,
        coalesced_count: u32,
        reason: PauseReason,
    },
    EventDroppedWhilePaused {
        flow_id: FlowId,
        event_id: String,
        reason: PauseReason,
    },
    DigestEntryAdded {
        digest_id: String,
        flow_id: FlowId,
        event_id: String,
        label: String,
        reason: DigestReason,
    },
    RunFinished {
        run_id: RunId,
        flow_id: FlowId,
        status: RunStatus,
        summary: String,
        dry_run: bool,
    },
    KillSwitchChanged {
        active: bool,
    },
}

/// Why an event was placed in the manual digest instead of running automatically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DigestReason {
    /// Event was already older than the trigger's stale threshold when received (Flux closed / sleep).
    WhileFluxClosed,
    /// Event waited in the pause queue longer than `max_wait_secs` and went stale.
    ExpiredWhilePaused,
    /// Per-flow pause queue reached capacity and evicted the oldest entry rather than dropping it.
    QueueOverflow,
    /// Pending approval expired before the user responded.
    ApprovalExpired,
    /// Flux exited or crashed while this run was in flight.
    InterruptedByCrash,
}

/// Options controlling dry-run simulation behavior.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct DryRunOptions {
    /// When `true`, simulated `Approval` nodes follow the `"rejected"` branch instead of `"approved"`.
    pub simulate_approval_reject: bool,
}

/// Complete report returned by a dry-run ("Тестовый прогон").
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DryRunReport {
    pub run_id: RunId,
    pub flow_id: FlowId,
    pub status: RunStatus,
    pub selected_agent: Option<String>,
    pub visited_nodes: Vec<NodeId>,
    pub traversed_edges: Vec<EdgeId>,
    pub steps: Vec<StepIoRecord>,
    pub simulated_approvals: Vec<ApprovalSummary>,
    pub pause_reason: Option<PauseReason>,
    pub summary: String,
    pub tainted_by_foreign_text: bool,
    /// Informational: whether live ingestion would have filtered this event as a self-echo.
    pub would_be_filtered_self_echo: bool,
    /// Informational: whether live ingestion would have routed this event to the stale digest.
    pub would_be_stale_digest: bool,
}

/// Result of calling [`crate::engine::FlowEngine::ingest_event`] for a single flow.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum IngestOutcome {
    Started(RunId),
    Queued {
        flow_id: FlowId,
        coalesce_key: String,
        coalesced_count: u32,
        reason: PauseReason,
    },
    Digested {
        digest_id: String,
        reason: DigestReason,
    },
    Skipped {
        reason: String,
    },
    DroppedWhilePaused {
        reason: PauseReason,
    },
}

/// Notification sent to Flux's notification center and optionally `flux.remote`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FlowNotification {
    pub kind: NotificationKind,
    pub flow_id: Option<FlowId>,
    pub title: String,
    pub body: String,
    pub send_to_remote: bool,
    pub metadata: BTreeMap<String, String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NotificationKind {
    ApprovalNeeded,
    QuotaPaused,
    RegionBlocked,
    ResourcePaused,
    DigestReady,
    KillSwitch,
    FlowInfo,
    FlowError,
}

/// Helper to build a safe, bounded log summary that never includes raw message text.
pub fn safe_summary(text: &str) -> String {
    let single_line: String = text
        .chars()
        .map(|c| {
            if matches!(c, '\n' | '\r' | '\t') {
                ' '
            } else {
                c
            }
        })
        .collect();
    crate::template::truncate_chars(single_line.trim(), MAX_LOG_SUMMARY_CHARS)
}

/// Utility for attaching an optional [`AgentId`] into a serializable field.
pub fn agent_id_string(agent: Option<&AgentId>) -> Option<String> {
    agent.map(|id| id.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(run: &str, status: RunStatus, steps: &[(&str, &str)]) -> RunLogEntry {
        RunLogEntry {
            private: false,
            run_id: RunId::new(run),
            flow_id: FlowId::from("f"),
            event_id: format!("ev-{run}"),
            started_at_unix: 1,
            finished_at_unix: 2,
            status,
            path: steps.iter().map(|(n, _)| NodeId::new(*n)).collect(),
            edges: Vec::new(),
            step_durations_ms: Vec::new(),
            summary: String::new(),
            agent_id: steps.last().map(|_| "claude".to_string()),
            session_id: steps.last().map(|(_, s)| s.to_string()),
            agent_steps: steps
                .iter()
                .map(|(n, s)| AgentStepSession {
                    node_id: NodeId::new(*n),
                    agent_id: "claude".into(),
                    session_id: s.to_string(),
                    cwd: Some(PathBuf::from("/work")),
                })
                .collect(),
        }
    }

    #[test]
    fn latest_run_entries_keeps_one_row_per_run_at_its_last_record() {
        let runs = latest_run_entries(vec![
            entry("run-1", RunStatus::Paused, &[("a", "s1")]),
            entry("run-2", RunStatus::Completed, &[]),
            entry("run-1", RunStatus::Completed, &[("b", "s2")]),
        ]);
        let ids: Vec<(&str, RunStatus)> = runs
            .iter()
            .map(|r| (r.run_id.as_str(), r.status.clone()))
            .collect();
        assert_eq!(
            ids,
            vec![
                ("run-2", RunStatus::Completed),
                ("run-1", RunStatus::Completed)
            ]
        );
        // The paused record's step is kept in front of the completed record's own.
        let steps: Vec<&str> = runs[1]
            .agent_steps
            .iter()
            .map(|s| s.session_id.as_str())
            .collect();
        assert_eq!(steps, vec!["s1", "s2"]);
    }

    #[test]
    fn old_entries_without_agent_steps_load_and_map_to_the_last_agent_node() {
        let old = r#"{"run_id":"run-9","flow_id":"f","event_id":"e","started_at_unix":1,
            "finished_at_unix":2,"status":"completed","path":["t","ag","send"],"edges":[],
            "step_durations_ms":[],"summary":"","agent_id":"claude","session_id":"s9"}"#;
        let entry: RunLogEntry = serde_json::from_str(old).unwrap();
        assert!(entry.agent_steps.is_empty());
        let steps = entry.agent_steps_or_legacy(|id| id.as_str() == "ag");
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].node_id.as_str(), "ag");
        assert_eq!(steps[0].session_id, "s9");
        assert_eq!(steps[0].cwd, None);
        // A new entry without steps writes no empty field.
        let mut fresh = entry.clone();
        fresh.session_id = None;
        assert!(
            !serde_json::to_string(&fresh)
                .unwrap()
                .contains("agent_steps")
        );
    }
}
