use crate::api::QueuedEvent;
use crate::event::{PauseReason, TriggerEvent};
use crate::model::queue::{EnqueueResult, PausedCheckpoint, PausedQueue, retry_hint_of};
use crate::model::{FlowId, NodeId, PausePolicy};

/// Hard per-flow cap on queued contexts to bound memory and encrypted state size.
pub const DEFAULT_MAX_QUEUE_PER_FLOW: usize = 50;

/// Maximum number of unread digest entries kept on disk.
pub const DEFAULT_MAX_DIGEST_ENTRIES: usize = 200;

/// Minimum backoff (seconds) applied when an item's `retry_after` already passed yet the blocker
/// is still active (e.g. DST shift or stale external status), preventing tight CPU spin loops.
pub const STALE_RETRY_BACKOFF_SECS: u64 = 60;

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
    ///
    /// [`DigestEntry`]: crate::DigestEntry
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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::event::EventSource;
    use serde_json::json;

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
