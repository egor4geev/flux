use std::collections::HashMap;

use crate::model::mailbox::{
    Envelope, MailboxAction, MailboxBook, MailboxState, PauseReason, TargetAvailability,
};

impl Default for MailboxBook {
    fn default() -> Self {
        Self::new()
    }
}

impl MailboxBook {
    /// Move pending follow-ups and the exchange budget together when the CLI assigns its id.
    pub(crate) fn bind_draft(&mut self, draft: &str, id: &str) {
        if draft != id
            && let Some(read) = self.receipts.remove(draft)
        {
            self.receipts.entry(id.to_owned()).or_default().extend(read);
        }
        if draft != id
            && let Some(state) = self.entries.remove(draft)
        {
            self.entries.insert(id.to_owned(), state);
        }
    }

    /// Creates an empty project mailbox book using [`MailboxState::DEFAULT_MAX_AUTO_EXCHANGES`].
    pub fn new() -> Self {
        Self::with_default_limit(MailboxState::DEFAULT_MAX_AUTO_EXCHANGES)
    }

    /// Creates an empty project mailbox book with a custom default per-session exchange limit.
    pub fn with_default_limit(default_max_auto_exchanges: u32) -> Self {
        Self {
            entries: HashMap::new(),
            receipts: Default::default(),
            default_max_auto_exchanges,
        }
    }

    /// Default per-session limit for newly created mailboxes.
    pub fn default_max_auto_exchanges(&self) -> u32 {
        self.default_max_auto_exchanges
    }

    /// Enqueues `envelope` for `target_session_id` and returns the pure [`MailboxAction`] to run.
    pub fn enqueue(
        &mut self,
        target_session_id: &str,
        envelope: Envelope,
        readiness: TargetAvailability,
    ) -> MailboxAction {
        if let TargetAvailability::Unavailable(reason) = readiness {
            return MailboxAction::Unavailable(reason);
        }
        if target_session_id.trim().is_empty() {
            return MailboxAction::Unavailable("Target session ID is empty.".into());
        }
        let default_limit = self.default_max_auto_exchanges;
        let state = self
            .entries
            .entry(target_session_id.to_string())
            .or_insert_with(|| MailboxState::with_limit(default_limit));
        let queue_len = state.enqueue(envelope);
        match readiness {
            TargetAvailability::ReadyNow => match state.try_take_next() {
                Ok(Some(env)) => MailboxAction::Deliver(env),
                Ok(None) => MailboxAction::Queue { queue_len: 0 },
                Err(reason) => MailboxAction::QueuePaused {
                    queue_len: state.len(),
                    reason,
                },
            },
            TargetAvailability::Busy => match state.pause_reason() {
                Some(reason) => MailboxAction::QueuePaused { queue_len, reason },
                None => MailboxAction::Queue { queue_len },
            },
            TargetAvailability::NeedsLoad => match state.check_pause_or_limit() {
                Some(reason) => MailboxAction::QueuePaused { queue_len, reason },
                None => MailboxAction::LoadThenDeliver { queue_len },
            },
            TargetAvailability::NeedsResume => match state.check_pause_or_limit() {
                Some(reason) => MailboxAction::QueuePaused { queue_len, reason },
                None => MailboxAction::ResumeThenDeliver { queue_len },
            },
            TargetAvailability::Unavailable(reason) => MailboxAction::Unavailable(reason),
        }
    }

    /// Checks whether `target_session_id` can deliver its next queued envelope given `readiness`.
    pub fn poll_delivery(
        &mut self,
        target_session_id: &str,
        readiness: TargetAvailability,
    ) -> Option<MailboxAction> {
        let state = self.entries.get_mut(target_session_id)?;
        if state.is_empty() {
            return None;
        }
        let queue_len = state.len();
        match readiness {
            TargetAvailability::ReadyNow => match state.try_take_next() {
                Ok(Some(env)) => Some(MailboxAction::Deliver(env)),
                Ok(None) => None,
                Err(reason) => Some(MailboxAction::QueuePaused {
                    queue_len: state.len(),
                    reason,
                }),
            },
            TargetAvailability::Busy => None,
            TargetAvailability::NeedsLoad => match state.check_pause_or_limit() {
                Some(reason) => Some(MailboxAction::QueuePaused { queue_len, reason }),
                None => Some(MailboxAction::LoadThenDeliver { queue_len }),
            },
            TargetAvailability::NeedsResume => match state.check_pause_or_limit() {
                Some(reason) => Some(MailboxAction::QueuePaused { queue_len, reason }),
                None => Some(MailboxAction::ResumeThenDeliver { queue_len }),
            },
            TargetAvailability::Unavailable(reason) => Some(MailboxAction::Unavailable(reason)),
        }
    }

    /// Marks `session_id` as paused by user Stop, creating its mailbox entry if needed so later
    /// replies stay queued instead of waking the stopped session. Returns `true` if state changed.
    pub fn pause_by_stop(&mut self, session_id: &str) -> bool {
        if session_id.trim().is_empty() {
            return false;
        }
        let default_limit = self.default_max_auto_exchanges;
        let state = self
            .entries
            .entry(session_id.to_string())
            .or_insert_with(|| MailboxState::with_limit(default_limit));
        let changed = !state.paused_by_stop();
        state.pause_by_stop();
        changed
    }

    /// Resets `session_id` completely and resets the exchange limit (preserving explicit Stops)
    /// on each child subagent when the user sends a new message. Returns `true` if anything changed.
    pub fn on_user_message(&mut self, session_id: &str, child_session_ids: &[String]) -> bool {
        let mut changed = false;
        if let Some(state) = self.entries.get_mut(session_id) {
            if state.auto_exchanges() > 0 || state.is_paused() {
                changed = true;
            }
            state.on_user_message();
        }
        for child_id in child_session_ids {
            if let Some(child) = self.entries.get_mut(child_id) {
                if child.auto_exchanges() > 0 || child.paused_by_limit() {
                    changed = true;
                }
                child.reset_exchange_limit();
            }
        }
        changed
    }

    pub(crate) fn reset_reply_budget(&mut self, parent: &str) {
        if let Some(state) = self.entries.get_mut(parent)
            && !state.is_paused()
        {
            state.reset_exchange_limit();
        }
    }

    /// Manually resumes `session_id`'s mailbox and resets its exchange counter.
    pub fn resume_manual(&mut self, session_id: &str) -> bool {
        let Some(state) = self.entries.get_mut(session_id) else {
            return false;
        };
        let changed = state.is_paused() || state.auto_exchanges() > 0;
        state.resume_manual();
        changed
    }

    /// Empties queued envelopes for `session_id` without removing pause/counter state.
    pub fn clear(&mut self, session_id: &str) -> bool {
        let Some(state) = self.entries.get_mut(session_id) else {
            return false;
        };
        if state.is_empty() {
            return false;
        }
        state.clear();
        true
    }

    /// Takes out the envelopes waiting for `session_id` that it has no need of.
    pub fn discard(&mut self, session_id: &str, needless: impl Fn(&Envelope) -> bool) -> bool {
        self.entries
            .get_mut(session_id)
            .is_some_and(|state| state.discard(needless))
    }

    /// Removes all mailbox state for a deleted session.
    pub fn remove(&mut self, session_id: &str) -> bool {
        self.receipts.remove(session_id);
        self.entries.remove(session_id).is_some()
    }

    /// Drops all mailbox state (for example when switching project roots).
    pub fn clear_all(&mut self) {
        self.entries.clear();
        self.receipts.clear();
    }

    /// Read-only access to `session_id`'s mailbox state, if initialized.
    pub fn state(&self, session_id: &str) -> Option<&MailboxState> {
        self.entries.get(session_id)
    }

    /// Number of queued envelopes currently waiting for `session_id`.
    pub fn queue_len(&self, session_id: &str) -> usize {
        self.entries.get(session_id).map_or(0, MailboxState::len)
    }

    /// The first child blocked on a task from this parent. A child can hit its budget
    /// before the parent's next reply arrives. Surface that pause to the parent too.
    pub(crate) fn paused_child(&self, parent: &str) -> Option<&str> {
        self.entries
            .iter()
            .filter_map(|(id, state)| {
                if !state.is_paused() {
                    return None;
                }
                let head = state.peek()?;
                (head.from_session_id == parent
                    && matches!(
                        head.kind,
                        crate::mailbox::EnvelopeKind::ParentTask
                            | crate::mailbox::EnvelopeKind::ParentFollowUp
                    ))
                .then_some(id.as_str())
            })
            .min()
    }

    /// Current pause reason for `session_id`, if any.
    pub fn pause_reason(&self, session_id: &str) -> Option<PauseReason> {
        self.entries
            .get(session_id)
            .and_then(MailboxState::pause_reason)
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use crate::model::mailbox::{EnvelopeKind, TurnInitiator, should_reply_to_parent};

    fn env(from: &str, label: &str, body: &str, kind: EnvelopeKind) -> Envelope {
        Envelope {
            from_session_id: from.into(),
            from_label: label.into(),
            body: body.into(),
            answer: None,
            created_at: SystemTime::UNIX_EPOCH,
            kind,
        }
    }

    #[test]
    fn child_limit_is_visible_only_to_the_parent_with_a_pending_task() {
        let mut book = MailboxBook::with_default_limit(1);
        let task = env("parent", "Lead", "Check", EnvelopeKind::ParentTask);
        book.enqueue("child", task.clone(), TargetAvailability::ReadyNow);
        assert!(book.paused_child("parent").is_none());
        book.enqueue("child", task, TargetAvailability::ReadyNow);
        assert_eq!(book.paused_child("parent"), Some("child"));
        assert!(book.paused_child("other").is_none());
        book.resume_manual("child");
        assert!(book.paused_child("parent").is_none());
        book.pause_by_stop("parent");
        book.enqueue(
            "parent",
            env("child", "Worker", "Done", EnvelopeKind::SubagentReply),
            TargetAvailability::ReadyNow,
        );
        assert!(book.paused_child("child").is_none());
    }

    #[test]
    fn immediate_delivery_to_free_agent_and_fifo_queue_when_busy() {
        let mut book = MailboxBook::new();
        let first = env("parent", "Parent", "Task 1", EnvelopeKind::ParentTask);
        let second = env("parent", "Parent", "Task 2", EnvelopeKind::ParentFollowUp);
        let third = env("parent", "Parent", "Task 3", EnvelopeKind::ParentFollowUp);

        // Ready target receives immediately.
        assert_eq!(
            book.enqueue("child", first.clone(), TargetAvailability::ReadyNow),
            MailboxAction::Deliver(first)
        );
        assert_eq!(book.queue_len("child"), 0);

        // Busy target queues in FIFO order.
        assert_eq!(
            book.enqueue("child", second.clone(), TargetAvailability::Busy),
            MailboxAction::Queue { queue_len: 1 }
        );
        assert_eq!(
            book.enqueue("child", third.clone(), TargetAvailability::Busy),
            MailboxAction::Queue { queue_len: 2 }
        );
        assert_eq!(book.poll_delivery("child", TargetAvailability::Busy), None);

        // Becoming idle delivers FIFO one at a time.
        assert_eq!(
            book.poll_delivery("child", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(second))
        );
        assert_eq!(book.queue_len("child"), 1);
        assert_eq!(
            book.poll_delivery("child", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(third))
        );
        assert_eq!(book.queue_len("child"), 0);
        assert_eq!(
            book.poll_delivery("child", TargetAvailability::ReadyNow),
            None
        );
    }

    #[test]
    fn reactive_wakeup_routes_only_parent_initiated_turns_and_isolates_user_turns() {
        let mut book = MailboxBook::new();
        let parent_id = "parent-1";
        let child_id = "child-1";

        // 1. Parent sends a task to child -> child runs with TurnInitiator::Parent.
        let task = env(parent_id, "Parent", "Audit auth", EnvelopeKind::ParentTask);
        let delivered = book.enqueue(child_id, task, TargetAvailability::ReadyNow);
        assert!(matches!(delivered, MailboxAction::Deliver(_)));
        let child_initiator = TurnInitiator::Parent {
            parent_session_id: parent_id.into(),
        };

        // Child finishes parent-initiated turn -> routes SubagentReply back to sleeping parent.
        let reply_target = should_reply_to_parent(&child_initiator);
        assert_eq!(reply_target, Some(parent_id));
        let reply = env(
            child_id,
            "Auditor",
            "Found 2 issues",
            EnvelopeKind::SubagentReply,
        );
        let wake = book.enqueue(
            reply_target.unwrap(),
            reply.clone(),
            TargetAvailability::ReadyNow,
        );
        assert_eq!(wake, MailboxAction::Deliver(reply));

        // Parent's turn triggered by SubagentReply must NOT route back to a grandparent.
        let parent_initiator = TurnInitiator::SubagentReply {
            child_session_id: child_id.into(),
        };
        assert_eq!(should_reply_to_parent(&parent_initiator), None);

        // 2. Human user messages the subagent directly -> TurnInitiator::User -> parent stays asleep.
        let user_turn_initiator = TurnInitiator::User;
        assert_eq!(should_reply_to_parent(&user_turn_initiator), None);
        assert_eq!(book.queue_len(parent_id), 0);
        assert_eq!(book.state(parent_id).unwrap().auto_exchanges(), 1);
    }

    #[test]
    fn default_ten_auto_exchanges_pauses_eleventh_delivery() {
        let mut book = MailboxBook::new();
        for idx in 1..=10 {
            let msg = env(
                "child",
                "Sub",
                &format!("reply-{idx}"),
                EnvelopeKind::SubagentReply,
            );
            assert_eq!(
                book.enqueue("parent", msg.clone(), TargetAvailability::ReadyNow),
                MailboxAction::Deliver(msg)
            );
        }
        assert_eq!(book.pause_reason("parent"), None);

        let eleventh = env("child", "Sub", "reply-11", EnvelopeKind::SubagentReply);
        assert_eq!(
            book.enqueue("parent", eleventh, TargetAvailability::ReadyNow),
            MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::ExchangeLimitReached,
            }
        );
        assert_eq!(
            book.pause_reason("parent"),
            Some(PauseReason::ExchangeLimitReached)
        );
        assert_eq!(book.queue_len("parent"), 1);

        // Subsequent poll while idle stays paused until user intervention.
        assert_eq!(
            book.poll_delivery("parent", TargetAvailability::ReadyNow),
            Some(MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::ExchangeLimitReached,
            })
        );
    }

    #[test]
    fn stop_pause_preserves_queue_across_idle_and_manual_resume_delivers() {
        let mut book = MailboxBook::new();
        // Stopping even before any mailbox entry exists must still pause future deliveries.
        assert!(book.pause_by_stop("parent"));
        assert!(!book.pause_by_stop("parent"));
        assert_eq!(
            book.pause_reason("parent"),
            Some(PauseReason::StoppedByUser)
        );

        let msg = env("child", "Sub", "Done", EnvelopeKind::SubagentReply);
        assert_eq!(
            book.enqueue("parent", msg.clone(), TargetAvailability::ReadyNow),
            MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::StoppedByUser,
            }
        );

        // Idle poll keeps the message queued while stopped.
        assert_eq!(
            book.poll_delivery("parent", TargetAvailability::ReadyNow),
            Some(MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::StoppedByUser,
            })
        );

        // Manual resume clears pause, resets counter, and next poll delivers immediately.
        assert!(book.resume_manual("parent"));
        assert_eq!(book.pause_reason("parent"), None);
        assert_eq!(
            book.poll_delivery("parent", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(msg))
        );
        assert_eq!(book.queue_len("parent"), 0);
        assert_eq!(book.state("parent").unwrap().auto_exchanges(), 1);
    }

    #[test]
    fn user_message_resets_parent_and_child_limits_while_preserving_child_stop() {
        let mut book = MailboxBook::with_default_limit(2);
        let child_limit = "child-limit";
        let child_stopped = "child-stopped";
        let children = vec![child_limit.to_string(), child_stopped.to_string()];

        // Exhaust parent and child_limit; explicitly stop child_stopped.
        for id in ["parent", child_limit, child_stopped] {
            for i in 1..=2 {
                let m = env("x", "X", &format!("{i}"), EnvelopeKind::ParentFollowUp);
                assert!(matches!(
                    book.enqueue(id, m, TargetAvailability::ReadyNow),
                    MailboxAction::Deliver(_)
                ));
            }
        }
        // Trigger limit pause on parent and child_limit.
        let overflow = env("x", "X", "3", EnvelopeKind::ParentFollowUp);
        assert_eq!(
            book.enqueue("parent", overflow.clone(), TargetAvailability::ReadyNow),
            MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::ExchangeLimitReached,
            }
        );
        assert_eq!(
            book.enqueue(child_limit, overflow.clone(), TargetAvailability::ReadyNow),
            MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::ExchangeLimitReached,
            }
        );
        book.pause_by_stop(child_stopped);
        assert_eq!(
            book.enqueue(child_stopped, overflow, TargetAvailability::ReadyNow),
            MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::StoppedByUser,
            }
        );

        // User sends a new message to parent.
        assert!(book.on_user_message("parent", &children));

        // Parent is completely reset (can deliver immediately on next idle).
        assert_eq!(book.pause_reason("parent"), None);
        assert_eq!(book.state("parent").unwrap().auto_exchanges(), 0);
        assert!(matches!(
            book.poll_delivery("parent", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(_))
        ));

        // child_limit has its limit reset and unpaused.
        assert_eq!(book.pause_reason(child_limit), None);
        assert_eq!(book.state(child_limit).unwrap().auto_exchanges(), 0);
        assert!(matches!(
            book.poll_delivery(child_limit, TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(_))
        ));

        // child_stopped got a fresh exchange counter, but remains paused by user Stop.
        assert_eq!(book.state(child_stopped).unwrap().auto_exchanges(), 0);
        assert_eq!(
            book.pause_reason(child_stopped),
            Some(PauseReason::StoppedByUser)
        );
        assert_eq!(
            book.poll_delivery(child_stopped, TargetAvailability::ReadyNow),
            Some(MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::StoppedByUser,
            })
        );
    }

    #[test]
    fn unloaded_needs_load_needs_resume_and_unavailable_transitions() {
        let mut book = MailboxBook::new();
        let m1 = env("p", "P", "wake", EnvelopeKind::SubagentReply);

        // Unavailable target does not enqueue or leak state.
        assert_eq!(
            book.enqueue(
                "deleted-session",
                m1.clone(),
                TargetAvailability::Unavailable("deleted".into()),
            ),
            MailboxAction::Unavailable("deleted".into())
        );
        assert!(book.state("deleted-session").is_none());

        // NeedsLoad queues and instructs host to load transcript first.
        assert_eq!(
            book.enqueue("loading-session", m1.clone(), TargetAvailability::NeedsLoad),
            MailboxAction::LoadThenDeliver { queue_len: 1 }
        );
        assert_eq!(
            book.poll_delivery("loading-session", TargetAvailability::NeedsLoad),
            Some(MailboxAction::LoadThenDeliver { queue_len: 1 })
        );
        assert_eq!(
            book.poll_delivery("loading-session", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(m1.clone()))
        );

        // NeedsResume queues and instructs host to resume unloaded session quietly.
        assert_eq!(
            book.enqueue(
                "unloaded-session",
                m1.clone(),
                TargetAvailability::NeedsResume
            ),
            MailboxAction::ResumeThenDeliver { queue_len: 1 }
        );
        // Once resumed on disk, host transitions through NeedsLoad then ReadyNow.
        assert_eq!(
            book.poll_delivery("unloaded-session", TargetAvailability::NeedsLoad),
            Some(MailboxAction::LoadThenDeliver { queue_len: 1 })
        );
        assert_eq!(
            book.poll_delivery("unloaded-session", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(m1.clone()))
        );

        // If target becomes unavailable while an envelope is queued, poll reports Unavailable cleanly.
        assert_eq!(
            book.enqueue("archived-later", m1, TargetAvailability::Busy),
            MailboxAction::Queue { queue_len: 1 }
        );
        assert_eq!(
            book.poll_delivery(
                "archived-later",
                TargetAvailability::Unavailable("archived".into()),
            ),
            Some(MailboxAction::Unavailable("archived".into()))
        );

        // Removing cleans up state completely.
        assert!(book.remove("archived-later"));
        assert!(!book.remove("archived-later"));
        assert_eq!(book.queue_len("archived-later"), 0);
    }

    #[test]
    fn paused_unloaded_session_does_not_request_load_or_resume() {
        let mut book = MailboxBook::new();
        book.pause_by_stop("sleeping");
        let msg = env("c", "C", "hi", EnvelopeKind::SubagentReply);
        assert_eq!(
            book.enqueue("sleeping", msg, TargetAvailability::NeedsResume),
            MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::StoppedByUser,
            }
        );
        assert_eq!(
            book.poll_delivery("sleeping", TargetAvailability::NeedsLoad),
            Some(MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::StoppedByUser,
            })
        );
    }

    #[test]
    fn busy_session_enqueues_eleventh_message_and_pauses_on_idle_until_resumed() {
        let mut book = MailboxBook::new();
        for idx in 1..=10 {
            let msg = env(
                "c",
                "Sub",
                &format!("turn-{idx}"),
                EnvelopeKind::SubagentReply,
            );
            assert_eq!(
                book.enqueue("parent", msg.clone(), TargetAvailability::ReadyNow),
                MailboxAction::Deliver(msg)
            );
        }
        // While parent is busy processing exchange #10, #11 arrives and queues normally.
        let eleventh = env("c", "Sub", "turn-11", EnvelopeKind::SubagentReply);
        assert_eq!(
            book.enqueue("parent", eleventh.clone(), TargetAvailability::Busy),
            MailboxAction::Queue { queue_len: 1 }
        );
        // When exchange #10 finishes and parent becomes idle, poll hits the limit and pauses.
        assert_eq!(
            book.poll_delivery("parent", TargetAvailability::ReadyNow),
            Some(MailboxAction::QueuePaused {
                queue_len: 1,
                reason: PauseReason::ExchangeLimitReached,
            })
        );
        assert_eq!(
            book.pause_reason("parent"),
            Some(PauseReason::ExchangeLimitReached)
        );
        // Manual resume delivers #11 cleanly.
        assert!(book.resume_manual("parent"));
        assert_eq!(
            book.poll_delivery("parent", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(eleventh))
        );
    }

    #[test]
    fn resuming_child_allows_reply_without_overriding_stop() {
        let mut book = MailboxBook::with_default_limit(1);
        let reply = env("child", "Review", "Answer", EnvelopeKind::SubagentReply);
        book.enqueue("parent", reply.clone(), TargetAvailability::ReadyNow);
        book.reset_reply_budget("parent");
        assert!(matches!(
            book.enqueue("parent", reply.clone(), TargetAvailability::ReadyNow),
            MailboxAction::Deliver(_)
        ));
        book.pause_by_stop("parent");
        book.reset_reply_budget("parent");
        assert!(matches!(
            book.enqueue("parent", reply, TargetAvailability::ReadyNow),
            MailboxAction::QueuePaused {
                reason: PauseReason::StoppedByUser,
                ..
            }
        ));
    }

    #[test]
    fn handshake_moves_followups_and_budget() {
        let mut book = MailboxBook::new();
        let task = env("p", "Parent", "first", EnvelopeKind::ParentTask);
        book.enqueue("draft", task, TargetAvailability::ReadyNow);
        let next = env("p", "Parent", "second", EnvelopeKind::ParentFollowUp);
        book.enqueue("draft", next.clone(), TargetAvailability::Busy);
        book.bind_draft("draft", "id");
        assert!(book.state("draft").is_none());
        assert_eq!(book.state("id").unwrap().auto_exchanges(), 1);
        assert_eq!(
            book.poll_delivery("id", TargetAvailability::ReadyNow),
            Some(MailboxAction::Deliver(next))
        );
    }
}
