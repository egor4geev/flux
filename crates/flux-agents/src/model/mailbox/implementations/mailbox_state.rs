use std::collections::VecDeque;

use crate::model::mailbox::{Envelope, MailboxState, PauseReason};

impl Default for MailboxState {
    fn default() -> Self {
        Self::new()
    }
}

impl MailboxState {
    pub fn new() -> Self {
        Self {
            queue: VecDeque::new(),
            paused_by_stop: false,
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

    /// Whether automatic delivery is paused because the user pressed Stop.
    pub fn paused_by_stop(&self) -> bool {
        self.paused_by_stop
    }

    pub fn is_paused(&self) -> bool {
        self.paused_by_stop
    }

    pub fn pause_reason(&self) -> Option<PauseReason> {
        self.paused_by_stop.then_some(PauseReason::StoppedByUser)
    }

    /// Pauses automatic delivery after the human user stopped the session.
    pub fn pause_by_stop(&mut self) {
        self.paused_by_stop = true;
    }

    /// A user message or manual Resume allows delivery again.
    pub fn resume_manual(&mut self) {
        self.paused_by_stop = false;
    }

    pub fn try_take_next(&mut self) -> Result<Option<Envelope>, PauseReason> {
        if self.queue.is_empty() {
            return Ok(None);
        }
        if let Some(reason) = self.pause_reason() {
            return Err(reason);
        }
        Ok(self.queue.pop_front())
    }

    /// Takes out the waiting envelopes the session has no need of. Returns `true` if any was.
    pub fn discard(&mut self, needless: impl Fn(&Envelope) -> bool) -> bool {
        let before = self.queue.len();
        self.queue.retain(|envelope| !needless(envelope));
        self.queue.len() != before
    }

    /// Empties all queued envelopes without changing the pause.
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
            foreign: None,
            from_session_id: "sender-1".into(),
            from_label: "Sender".into(),
            body: body.into(),
            answer: None,
            created_at: SystemTime::UNIX_EPOCH,
            kind: EnvelopeKind::ParentFollowUp,
        }
    }

    #[test]
    fn fifo_order_across_many_messages() {
        let mut state = MailboxState::new();
        assert_eq!(state.try_take_next(), Ok(None));

        for idx in 1..=11 {
            assert_eq!(state.enqueue(sample_envelope(&format!("msg-{idx}"))), idx);
        }
        assert_eq!(state.peek().unwrap().body, "msg-1");
        assert_eq!(state.queued().len(), 11);

        for idx in 1..=11 {
            let env = state.try_take_next().unwrap().unwrap();
            assert_eq!(env.body, format!("msg-{idx}"));
            assert!(!state.is_paused());
        }

        assert!(state.is_empty());
    }

    #[test]
    fn stop_pause_and_manual_resume() {
        let mut state = MailboxState::new();
        state.enqueue(sample_envelope("first"));
        state.enqueue(sample_envelope("second"));
        state.enqueue(sample_envelope("third"));

        assert_eq!(state.try_take_next().unwrap().unwrap().body, "first");
        state.pause_by_stop();
        assert!(state.paused_by_stop());
        assert_eq!(state.pause_reason(), Some(PauseReason::StoppedByUser));
        assert_eq!(state.try_take_next(), Err(PauseReason::StoppedByUser));
        assert_eq!(state.len(), 2);

        // Manual resume clears Stop pause and delivers FIFO.
        state.resume_manual();
        assert!(!state.is_paused());
        assert_eq!(state.try_take_next().unwrap().unwrap().body, "second");

        assert_eq!(state.try_take_next().unwrap().unwrap().body, "third");
        assert!(state.is_empty());
    }

    #[test]
    fn an_answer_the_parent_has_read_leaves_the_queue_and_the_rest_waits() {
        let mut state = MailboxState::new();
        let report = Envelope {
            answer: Some(3),
            ..sample_envelope("On it.\n\nThe report")
        };
        state.enqueue(report);
        state.enqueue(sample_envelope("[Turn ended with error]"));
        let read = |letter: &Envelope| letter.answer == Some(3);
        assert!(state.discard(read));
        assert!(!state.discard(read));
        let next = state.try_take_next().unwrap().unwrap();
        assert_eq!(next.body, "[Turn ended with error]");
    }

    #[test]
    fn clear_drops_queue_without_touching_pause() {
        let mut state = MailboxState::new();
        state.enqueue(sample_envelope("a"));
        state.enqueue(sample_envelope("b"));
        assert!(state.try_take_next().unwrap().is_some());
        state.pause_by_stop();

        state.clear();
        assert!(state.is_empty());
        assert!(state.paused_by_stop());
        // Empty queue returns Ok(None) even while paused.
        assert_eq!(state.try_take_next(), Ok(None));
    }
}
