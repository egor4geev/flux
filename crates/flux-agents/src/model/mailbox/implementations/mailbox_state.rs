use std::collections::VecDeque;

use crate::model::mailbox::{Envelope, MailboxState, PauseReason};

impl Default for MailboxState {
    fn default() -> Self {
        Self::new()
    }
}

impl MailboxState {
    /// Default consecutive automated deliveries allowed before pausing for user review.
    pub const DEFAULT_MAX_AUTO_EXCHANGES: u32 = 10;

    /// Creates an empty mailbox with [`Self::DEFAULT_MAX_AUTO_EXCHANGES`].
    pub fn new() -> Self {
        Self::with_limit(Self::DEFAULT_MAX_AUTO_EXCHANGES)
    }

    /// Creates an empty mailbox with a custom consecutive automated-exchange limit.
    pub fn with_limit(max_auto_exchanges: u32) -> Self {
        Self {
            queue: VecDeque::new(),
            auto_exchanges: 0,
            max_auto_exchanges,
            paused_by_stop: false,
            paused_by_limit: false,
        }
    }

    /// Appends `envelope` to the back of the FIFO queue and returns the new queue length.
    pub fn enqueue(&mut self, envelope: Envelope) -> usize {
        self.queue.push_back(envelope);
        self.queue.len()
    }

    /// Number of envelopes currently waiting in the queue.
    pub fn len(&self) -> usize {
        self.queue.len()
    }

    /// Whether the queue has no waiting envelopes.
    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Peeks at the next envelope to be delivered without removing it.
    pub fn peek(&self) -> Option<&Envelope> {
        self.queue.front()
    }

    /// Read-only view of all queued envelopes in FIFO order.
    pub fn queued(&self) -> &VecDeque<Envelope> {
        &self.queue
    }

    /// Number of consecutive automated deliveries performed since the last reset.
    pub fn auto_exchanges(&self) -> u32 {
        self.auto_exchanges
    }

    /// Maximum consecutive automated deliveries allowed before pausing.
    pub fn max_auto_exchanges(&self) -> u32 {
        self.max_auto_exchanges
    }

    /// Whether automatic delivery is paused because the user pressed Stop.
    pub fn paused_by_stop(&self) -> bool {
        self.paused_by_stop
    }

    /// Whether automatic delivery is paused because the exchange limit was reached.
    pub fn paused_by_limit(&self) -> bool {
        self.paused_by_limit
    }

    /// Whether automatic delivery is paused for any reason.
    pub fn is_paused(&self) -> bool {
        self.paused_by_stop || self.paused_by_limit
    }

    /// Current pause reason, prioritizing an explicit user Stop over the exchange limit.
    pub fn pause_reason(&self) -> Option<PauseReason> {
        if self.paused_by_stop {
            Some(PauseReason::StoppedByUser)
        } else if self.paused_by_limit {
            Some(PauseReason::ExchangeLimitReached)
        } else {
            None
        }
    }

    /// Pauses automatic delivery after the human user stopped the session.
    pub fn pause_by_stop(&mut self) {
        self.paused_by_stop = true;
    }

    /// Resets the automated exchange budget and clears both pause flags after a user message.
    pub fn on_user_message(&mut self) {
        self.auto_exchanges = 0;
        self.paused_by_stop = false;
        self.paused_by_limit = false;
    }

    /// Resets only the automated exchange budget (preserving an explicit user Stop pause).
    pub fn reset_exchange_limit(&mut self) {
        self.auto_exchanges = 0;
        self.paused_by_limit = false;
    }

    /// Manually resumes a paused mailbox and grants a fresh automated exchange budget.
    pub fn resume_manual(&mut self) {
        self.auto_exchanges = 0;
        self.paused_by_stop = false;
        self.paused_by_limit = false;
    }

    /// Attempts to pop the next envelope for delivery, enforcing pause flags and exchange limits.
    pub fn try_take_next(&mut self) -> Result<Option<Envelope>, PauseReason> {
        if self.queue.is_empty() {
            return Ok(None);
        }
        if let Some(reason) = self.check_pause_or_limit() {
            return Err(reason);
        }
        self.auto_exchanges = self.auto_exchanges.saturating_add(1);
        Ok(self.queue.pop_front())
    }

    /// Checks pause flags and transitions into `paused_by_limit` if the exchange budget is spent.
    pub(in crate::model::mailbox) fn check_pause_or_limit(&mut self) -> Option<PauseReason> {
        if self.paused_by_stop {
            return Some(PauseReason::StoppedByUser);
        }
        if self.paused_by_limit {
            return Some(PauseReason::ExchangeLimitReached);
        }
        if self.auto_exchanges >= self.max_auto_exchanges {
            self.paused_by_limit = true;
            return Some(PauseReason::ExchangeLimitReached);
        }
        None
    }

    /// Takes out the waiting envelopes the session has no need of. Returns `true` if any was.
    pub fn discard(&mut self, needless: impl Fn(&Envelope) -> bool) -> bool {
        let before = self.queue.len();
        self.queue.retain(|envelope| !needless(envelope));
        self.queue.len() != before
    }

    /// Empties all queued envelopes without changing pause flags or exchange counters.
    pub fn clear(&mut self) {
        self.queue.clear();
    }
}

#[cfg(test)]
mod tests {
    use std::time::SystemTime;

    use super::*;
    use crate::model::mailbox::EnvelopeKind;

    fn sample_envelope(body: &str) -> Envelope {
        Envelope {
            from_session_id: "sender-1".into(),
            from_label: "Sender".into(),
            body: body.into(),
            answer: None,
            created_at: SystemTime::UNIX_EPOCH,
            kind: EnvelopeKind::ParentFollowUp,
        }
    }

    #[test]
    fn fifo_order_and_default_exchange_limit_of_ten() {
        let mut state = MailboxState::new();
        assert_eq!(state.max_auto_exchanges(), 10);
        assert_eq!(state.try_take_next(), Ok(None));

        for idx in 1..=11 {
            assert_eq!(state.enqueue(sample_envelope(&format!("msg-{idx}"))), idx);
        }
        assert_eq!(state.peek().unwrap().body, "msg-1");
        assert_eq!(state.queued().len(), 11);

        for idx in 1..=10 {
            let env = state.try_take_next().unwrap().unwrap();
            assert_eq!(env.body, format!("msg-{idx}"));
            assert_eq!(state.auto_exchanges(), idx as u32);
            assert!(!state.is_paused());
        }

        // 11th delivery hits the limit, sets paused_by_limit, and keeps the envelope queued.
        assert_eq!(
            state.try_take_next(),
            Err(PauseReason::ExchangeLimitReached)
        );
        assert!(state.paused_by_limit());
        assert!(!state.paused_by_stop());
        assert_eq!(
            state.pause_reason(),
            Some(PauseReason::ExchangeLimitReached)
        );
        assert_eq!(state.len(), 1);
        assert_eq!(state.peek().unwrap().body, "msg-11");
    }

    #[test]
    fn stop_pause_user_message_reset_and_manual_resume() {
        let mut state = MailboxState::with_limit(2);
        state.enqueue(sample_envelope("first"));
        state.enqueue(sample_envelope("second"));
        state.enqueue(sample_envelope("third"));

        assert_eq!(state.try_take_next().unwrap().unwrap().body, "first");
        state.pause_by_stop();
        assert!(state.paused_by_stop());
        assert_eq!(state.pause_reason(), Some(PauseReason::StoppedByUser));
        assert_eq!(state.try_take_next(), Err(PauseReason::StoppedByUser));
        assert_eq!(state.len(), 2);

        // `reset_exchange_limit` clears budget/limit pause but preserves explicit Stop pause.
        state.reset_exchange_limit();
        assert_eq!(state.auto_exchanges(), 0);
        assert!(state.paused_by_stop());
        assert_eq!(state.try_take_next(), Err(PauseReason::StoppedByUser));

        // Manual resume clears Stop pause and delivers FIFO.
        state.resume_manual();
        assert!(!state.is_paused());
        assert_eq!(state.try_take_next().unwrap().unwrap().body, "second");

        // User message clears both pauses and resets the exchange counter.
        state.pause_by_stop();
        state.on_user_message();
        assert!(!state.is_paused());
        assert_eq!(state.auto_exchanges(), 0);
        assert_eq!(state.try_take_next().unwrap().unwrap().body, "third");
        assert!(state.is_empty());
    }

    #[test]
    fn an_answer_the_parent_has_read_leaves_the_queue_and_the_rest_waits() {
        let mut state = MailboxState::new();
        let report = Envelope {
            answer: Some("The report".into()),
            ..sample_envelope("On it.\n\nThe report")
        };
        state.enqueue(report);
        state.enqueue(sample_envelope("[Turn ended with error]"));
        let read = |letter: &Envelope| letter.answer.as_deref() == Some("The report");
        assert!(state.discard(read));
        assert!(!state.discard(read));
        // What was dropped doesn't count as an exchange.
        assert_eq!(state.auto_exchanges(), 0);
        let next = state.try_take_next().unwrap().unwrap();
        assert_eq!(next.body, "[Turn ended with error]");
    }

    #[test]
    fn clear_drops_queue_without_touching_pause_or_counters() {
        let mut state = MailboxState::with_limit(5);
        state.enqueue(sample_envelope("a"));
        state.enqueue(sample_envelope("b"));
        assert!(state.try_take_next().unwrap().is_some());
        state.pause_by_stop();

        state.clear();
        assert!(state.is_empty());
        assert_eq!(state.auto_exchanges(), 1);
        assert!(state.paused_by_stop());
        // Empty queue returns Ok(None) even while paused.
        assert_eq!(state.try_take_next(), Ok(None));
    }
}
