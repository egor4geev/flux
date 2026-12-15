//! Pause queue with context coalescing, mid-run checkpoints, staleness expiry into the manual
//! digest, and non-burst FIFO draining (author decision 2026-12-07).
//!
//! When a flow cannot run immediately (quota reserve reached, region blocked, battery/thermal
//! throttling, quiet hours, concurrency cap, or same-context in-flight lock):
//! - [`PausePolicy::DropWhilePaused`] drops fresh timer events (mid-run checkpoints with prior
//!   side effects are never dropped).
//! - [`PausePolicy::QueueAndRun`] and [`PausePolicy::WaitUntilStaleThenDigest`] store one entry
//!   per `(flow_id, coalesce_key)` inside the encrypted state vault. Subsequent events for the
//!   same chat/task update the existing entry only if newer (`created_at_unix >= existing`),
//!   preserving the newest payload and trigger metadata.
//! - Mid-run pauses save a [`PausedCheckpoint`] so resuming continues from the paused node without
//!   re-executing upstream side effects.
//! - Entries under [`PausePolicy::WaitUntilStaleThenDigest`] whose latest event is older than
//!   `max_wait_secs` are swept out of the queue into the manual [`DigestEntry`] list so Flux never
//!   fires stale automated replies hours later.
//! - When `max_per_flow` is reached, the evicted oldest entry is returned to the caller so the
//!   engine moves it to the digest instead of silently losing work.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::event::{DigestReason, PauseReason, RunId, TriggerEvent};
use crate::model::{EdgeId, FlowId, NodeId, PausePolicy, WorkKind};
use crate::security::RunSecurityContext;

/// Hard per-flow cap on queued contexts to bound memory and encrypted state size.
pub const DEFAULT_MAX_QUEUE_PER_FLOW: usize = 50;

/// Maximum number of unread digest entries kept on disk.
pub const DEFAULT_MAX_DIGEST_ENTRIES: usize = 200;

/// Minimum backoff (seconds) applied when an item's `retry_after` already passed yet the blocker
/// is still active (e.g. DST shift or stale external status), preventing tight CPU spin loops.
pub const STALE_RETRY_BACKOFF_SECS: u64 = 60;

/// Saved mid-run execution state when a workflow pauses after already running earlier nodes.
/// Resuming continues directly from `resume_nodes` instead of replaying from the trigger.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PausedCheckpoint {
    pub run_id: RunId,
    /// Nodes still to execute (starts with the paused node itself, followed by any pending sibling
    /// fan-out nodes from the DAG queue).
    pub resume_nodes: Vec<NodeId>,
    pub context_key: String,
    pub work_kind: WorkKind,
    pub selected_agent: Option<String>,
    pub security: RunSecurityContext,
    pub variables: Value,
    pub path: Vec<NodeId>,
    pub edges: Vec<EdgeId>,
    pub step_durations_ms: Vec<(NodeId, u64)>,
    pub started_at_unix: u64,
    pub did_send_action: bool,
    /// True once at least one external/agent step ran before the pause (so re-running from the
    /// trigger would duplicate work or side effects).
    pub has_prior_steps: bool,
    /// Active project/worktree directory resolved before the pause (preserved across resume).
    #[serde(default)]
    pub resolved_project: Option<PathBuf>,
    /// Temporary worktrees `(repo_root, worktree_path, cleanup_on_finish)` created earlier in this run.
    #[serde(default)]
    pub active_worktrees: Vec<(PathBuf, PathBuf, bool)>,
    /// True once an executed step in this run read or wrote a target in `flow.private_targets`.
    #[serde(default)]
    pub touched_private_target: bool,
}

/// One coalesced entry (or mid-run checkpoint) waiting in the pause queue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QueuedEvent {
    pub flow_id: FlowId,
    pub trigger_node_id: NodeId,
    pub coalesce_key: String,
    pub policy: PausePolicy,
    pub reason: PauseReason,
    pub first_queued_at_unix: u64,
    pub last_updated_at_unix: u64,
    /// Earliest known timestamp when retrying makes sense (`resets_at`, quiet hours end, cooldown).
    pub retry_after_unix: Option<u64>,
    /// How many events were coalesced into this single slot (>= 1).
    pub coalesced_count: u32,
    /// Whether a pause notification/pause-branch was already sent for this queued item.
    #[serde(default)]
    pub pause_notified: bool,
    /// Most recent event payload for this context.
    pub latest_event: TriggerEvent,
    /// Optional mid-run checkpoint so resuming does not re-execute nodes before the pause point.
    #[serde(default)]
    pub checkpoint: Option<PausedCheckpoint>,
}

/// One item in the "While Flux was closed / skipped while paused" manual digest.
/// Stored inside the encrypted vault (`flow-state.bin`) — never plaintext on disk.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DigestEntry {
    pub digest_id: String,
    pub flow_id: FlowId,
    pub trigger_node_id: NodeId,
    pub coalesce_key: String,
    pub reason: DigestReason,
    pub added_at_unix: u64,
    pub coalesced_count: u32,
    pub event: TriggerEvent,
}

/// Result of attempting to enqueue an event on pause.
#[derive(Debug, Clone, PartialEq)]
pub enum EnqueueResult {
    Queued {
        coalesced_count: u32,
        /// If the per-flow cap was exceeded, the oldest entry that was evicted (caller moves it
        /// to the digest rather than silently dropping it).
        evicted: Option<Box<QueuedEvent>>,
    },
    Dropped,
}

/// Persisted pause queue (serialized inside encrypted `flow-state.bin`).
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PausedQueue {
    items: Vec<QueuedEvent>,
}

impl PausedQueue {
    pub fn items(&self) -> &[QueuedEvent] {
        &self.items
    }

    pub fn is_empty(&self) -> bool {
        self.items.is_empty()
    }

    pub fn len(&self) -> usize {
        self.items.len()
    }

    /// Enqueues or coalesces `event` according to `policy`.
    #[allow(clippy::too_many_arguments)]
    pub fn enqueue(
        &mut self,
        flow_id: FlowId,
        trigger_node_id: NodeId,
        coalesce_key: String,
        policy: PausePolicy,
        reason: PauseReason,
        event: TriggerEvent,
        now_unix: u64,
        max_per_flow: usize,
        checkpoint: Option<PausedCheckpoint>,
        front: bool,
        preserved_count: Option<u32>,
    ) -> EnqueueResult {
        // Never drop an in-flight checkpoint that already ran earlier steps (or an approved run).
        if matches!(policy, PausePolicy::DropWhilePaused) && checkpoint.is_none() {
            return EnqueueResult::Dropped;
        }

        let retry_after_unix = retry_hint_of(&reason).map(|ts| {
            if ts <= now_unix {
                now_unix.saturating_add(STALE_RETRY_BACKOFF_SECS)
            } else {
                ts
            }
        });

        // Coalesce into existing slot for the same (flow_id, coalesce_key) when neither has a
        // conflicting mid-run checkpoint with prior side effects.
        if let Some(existing) = self
            .items
            .iter_mut()
            .find(|item| item.flow_id == flow_id && item.coalesce_key == coalesce_key)
        {
            if event.created_at_unix >= existing.latest_event.created_at_unix {
                existing.latest_event = event;
                existing.trigger_node_id = trigger_node_id;
                existing.policy = policy;
            }
            existing.last_updated_at_unix = now_unix;
            existing.reason = reason;
            existing.retry_after_unix = retry_after_unix;
            if existing.checkpoint.is_none() {
                existing.checkpoint = checkpoint;
            }
            existing.coalesced_count = existing
                .coalesced_count
                .saturating_add(preserved_count.unwrap_or(1));
            return EnqueueResult::Queued {
                coalesced_count: existing.coalesced_count,
                evicted: None,
            };
        }

        // Enforce per-flow cap by evicting the oldest entry for this flow and returning it so
        // callers can preserve it in the digest.
        let cap = max_per_flow.max(1);
        let flow_count = self.items.iter().filter(|i| i.flow_id == flow_id).count();
        let evicted = if flow_count >= cap {
            self.items
                .iter()
                .position(|i| i.flow_id == flow_id)
                .map(|oldest_pos| Box::new(self.items.remove(oldest_pos)))
        } else {
            None
        };

        let count = preserved_count.unwrap_or(1).max(1);
        let entry = QueuedEvent {
            flow_id,
            trigger_node_id,
            coalesce_key,
            policy,
            reason,
            first_queued_at_unix: now_unix,
            last_updated_at_unix: now_unix,
            retry_after_unix,
            coalesced_count: count,
            pause_notified: checkpoint.is_some(),
            latest_event: event,
            checkpoint,
        };
        if front {
            self.items.insert(0, entry);
        } else {
            self.items.push(entry);
        }

        EnqueueResult::Queued {
            coalesced_count: count,
            evicted,
        }
    }

    /// Updates `retry_after_unix` and `reason` for an existing queued item (used when a check
    /// confirms an item is still blocked, pushing its next wake strictly into the future to prevent
    /// tight CPU spin loops).
    pub fn postpone(
        &mut self,
        flow_id: &FlowId,
        coalesce_key: &str,
        retry_after_unix: Option<u64>,
        new_reason: Option<PauseReason>,
    ) {
        if let Some(item) = self
            .items
            .iter_mut()
            .find(|i| &i.flow_id == flow_id && i.coalesce_key == coalesce_key)
        {
            item.retry_after_unix = retry_after_unix;
            if let Some(reason) = new_reason {
                item.reason = reason;
            }
        }
    }

    /// Sweeps any `WaitUntilStaleThenDigest` items whose latest event has exceeded `max_wait_secs`
    /// and returns them for conversion into [`DigestEntry`] records.
    pub fn sweep_expired(&mut self, now_unix: u64) -> Vec<QueuedEvent> {
        let mut expired = Vec::new();
        let mut kept = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            let is_expired = match item.policy {
                PausePolicy::WaitUntilStaleThenDigest { max_wait_secs } => {
                    max_wait_secs == 0
                        || now_unix.saturating_sub(item.latest_event.created_at_unix)
                            > max_wait_secs
                }
                PausePolicy::QueueAndRun | PausePolicy::DropWhilePaused => false,
            };
            if is_expired {
                expired.push(item);
            } else {
                kept.push(item);
            }
        }
        self.items = kept;
        expired
    }

    /// Keeps only the entries matching `keep`.
    pub fn retain(&mut self, keep: impl FnMut(&QueuedEvent) -> bool) {
        self.items.retain(keep);
    }

    /// Removes and returns the first entry matching `predicate` (FIFO order).
    pub fn pop_first_matching(
        &mut self,
        mut predicate: impl FnMut(&QueuedEvent) -> bool,
    ) -> Option<QueuedEvent> {
        let pos = self.items.iter().position(&mut predicate)?;
        Some(self.items.remove(pos))
    }

    /// Removes all queued entries belonging to `flow_id`.
    /// Removes and returns all queued items belonging to `flow_id`.
    pub fn remove_flow(&mut self, flow_id: &FlowId) -> Vec<QueuedEvent> {
        let mut removed = Vec::new();
        let mut kept = Vec::with_capacity(self.items.len());
        for item in self.items.drain(..) {
            if &item.flow_id == flow_id {
                removed.push(item);
            } else {
                kept.push(item);
            }
        }
        self.items = kept;
        removed
    }

    /// Earliest future unix timestamp when any enabled queued item either becomes eligible for
    /// retry or expires into the digest. Disabled flows are ignored (preventing 100% CPU spin).
    pub fn next_wake_at_for(
        &self,
        now_unix: u64,
        mut is_flow_enabled: impl FnMut(&FlowId) -> bool,
    ) -> Option<u64> {
        let mut earliest: Option<u64> = None;
        let mut consider = |ts: u64| {
            earliest = Some(match earliest {
                Some(prev) => prev.min(ts),
                None => ts,
            });
        };

        for item in &self.items {
            if !is_flow_enabled(&item.flow_id) {
                continue;
            }
            if let Some(retry) = item.retry_after_unix {
                consider(retry);
            }
            if let PausePolicy::WaitUntilStaleThenDigest { max_wait_secs } = item.policy {
                let expires = item
                    .latest_event
                    .created_at_unix
                    .saturating_add(max_wait_secs)
                    .saturating_add(1);
                consider(expires.max(now_unix));
            }
        }

        earliest
    }
}

/// Extracts a scheduled retry timestamp from a [`PauseReason`], if known.
pub fn retry_hint_of(reason: &PauseReason) -> Option<u64> {
    match reason {
        PauseReason::QuotaExhausted { resets_at_unix } => *resets_at_unix,
        PauseReason::QuietHours { ends_at_unix } => Some(*ends_at_unix),
        PauseReason::CooldownActive { ends_at_unix } => Some(*ends_at_unix),
        PauseReason::RegionBlocked { .. }
        | PauseReason::RegionChecking
        | PauseReason::NoReadyAgent
        | PauseReason::OnBattery
        | PauseReason::ThermalThrottling
        | PauseReason::LowDiskSpace { .. }
        | PauseReason::ConcurrencyLimit { .. }
        | PauseReason::ContextBusy => None,
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use crate::event::EventSource;

    use super::*;

    fn event(id: &str, at: u64, text: &str) -> TriggerEvent {
        TriggerEvent {
            event_id: id.into(),
            plugin_id: "flux.fluxgram".into(),
            trigger_id: "new_message".into(),
            created_at_unix: at,
            source: EventSource::OtherPerson,
            is_self_echo: false,
            origin_target: Some("chat-1".into()),
            label: "chat-1".into(),
            payload: json!({ "text": text }),
            scope: Default::default(),
            attachments: Vec::new(),
        }
    }

    #[test]
    fn coalesces_keeps_newer_event_and_updates_trigger_metadata() {
        let mut q = PausedQueue::default();
        let reason = PauseReason::QuotaExhausted {
            resets_at_unix: Some(5000),
        };
        let r1 = q.enqueue(
            FlowId::from("tg"),
            NodeId::from("t1"),
            "chat-1".into(),
            PausePolicy::WaitUntilStaleThenDigest {
                max_wait_secs: 1800,
            },
            reason.clone(),
            event("e2", 1020, "newer"),
            1020,
            50,
            None,
            false,
            None,
        );
        // An older re-paused event arriving afterwards must NOT overwrite the newer event!
        let r2 = q.enqueue(
            FlowId::from("tg"),
            NodeId::from("t-old"),
            "chat-1".into(),
            PausePolicy::QueueAndRun,
            reason.clone(),
            event("e1", 1000, "older"),
            1025,
            50,
            None,
            false,
            None,
        );
        // A strictly newer event on a different trigger node updates trigger_node_id & policy!
        let r3 = q.enqueue(
            FlowId::from("tg"),
            NodeId::from("t2"),
            "chat-1".into(),
            PausePolicy::QueueAndRun,
            reason,
            event("e3", 1050, "newest"),
            1050,
            50,
            None,
            false,
            None,
        );
        assert!(matches!(
            r1,
            EnqueueResult::Queued {
                coalesced_count: 1,
                evicted: None
            }
        ));
        assert!(matches!(
            r2,
            EnqueueResult::Queued {
                coalesced_count: 2,
                evicted: None
            }
        ));
        assert!(matches!(
            r3,
            EnqueueResult::Queued {
                coalesced_count: 3,
                evicted: None
            }
        ));
        assert_eq!(q.len(), 1);
        assert_eq!(q.items()[0].latest_event.event_id, "e3");
        assert_eq!(q.items()[0].trigger_node_id, NodeId::from("t2"));
        assert_eq!(q.items()[0].policy, PausePolicy::QueueAndRun);
    }

    #[test]
    fn expires_stale_chat_entries_while_keeping_queue_and_run_tasks() {
        let mut q = PausedQueue::default();
        let reason = PauseReason::QuotaExhausted {
            resets_at_unix: Some(10_000),
        };
        q.enqueue(
            FlowId::from("tg"),
            NodeId::from("t1"),
            "chat-1".into(),
            PausePolicy::WaitUntilStaleThenDigest {
                max_wait_secs: 1800,
            },
            reason.clone(),
            event("e-chat", 1000, "ping"),
            1000,
            50,
            None,
            false,
            None,
        );
        q.enqueue(
            FlowId::from("tracker"),
            NodeId::from("y1"),
            "FLUX-419".into(),
            PausePolicy::QueueAndRun,
            reason,
            event("e-task", 1000, "fix bug"),
            1000,
            50,
            None,
            false,
            None,
        );

        assert!(q.sweep_expired(2800).is_empty());
        let expired = q.sweep_expired(2801);
        assert_eq!(expired.len(), 1);
        assert_eq!(expired[0].flow_id, FlowId::from("tg"));
        assert_eq!(q.len(), 1);
        assert_eq!(q.items()[0].flow_id, FlowId::from("tracker"));
    }

    #[test]
    fn eviction_returns_oldest_entry_instead_of_dropping_silently() {
        let mut q = PausedQueue::default();
        let reason = PauseReason::QuotaExhausted {
            resets_at_unix: Some(5000),
        };
        q.enqueue(
            FlowId::from("tracker"),
            NodeId::from("y1"),
            "T-1".into(),
            PausePolicy::QueueAndRun,
            reason.clone(),
            event("e1", 1000, "first"),
            1000,
            2,
            None,
            false,
            None,
        );
        q.enqueue(
            FlowId::from("tracker"),
            NodeId::from("y1"),
            "T-2".into(),
            PausePolicy::QueueAndRun,
            reason.clone(),
            event("e2", 1001, "second"),
            1001,
            2,
            None,
            false,
            None,
        );
        let res = q.enqueue(
            FlowId::from("tracker"),
            NodeId::from("y1"),
            "T-3".into(),
            PausePolicy::QueueAndRun,
            reason,
            event("e3", 1002, "third"),
            1002,
            2,
            None,
            false,
            None,
        );
        match res {
            EnqueueResult::Queued {
                evicted: Some(evicted),
                ..
            } => assert_eq!(evicted.coalesce_key, "T-1"),
            other => panic!("expected evicted T-1, got {other:?}"),
        }
    }

    #[test]
    fn drop_while_paused_never_enqueues() {
        let mut q = PausedQueue::default();
        let res = q.enqueue(
            FlowId::from("cron"),
            NodeId::from("c1"),
            "cron".into(),
            PausePolicy::DropWhilePaused,
            PauseReason::QuotaExhausted {
                resets_at_unix: Some(5000),
            },
            event("tick-1", 1000, ""),
            1000,
            50,
            None,
            false,
            None,
        );
        assert_eq!(res, EnqueueResult::Dropped);
        assert!(q.is_empty());
    }
}
