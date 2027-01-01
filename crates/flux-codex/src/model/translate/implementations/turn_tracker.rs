//! Which turn of the thread is the current one, while messages, answers and ends of turns arrive
//! in any order.

use std::time::Instant;

use crate::model::translate::CodexTranslator;

impl CodexTranslator {
    pub fn active_turn_id(&self) -> Option<&str> {
        self.active_turn_id.as_deref()
    }

    /// A message leaves for Codex. Returns the count of Stops so far, for [`Self::was_stopped`].
    pub(crate) fn begin_send(&mut self) -> u64 {
        self.turns.sending += 1;
        self.turns.stops
    }

    /// The message became a turn, joined one, or failed.
    pub(crate) fn end_send(&mut self) {
        self.turns.sending = self.turns.sending.saturating_sub(1);
        if self.turns.sending == 0 {
            self.turns.superseded = None;
        }
    }

    /// `turn/start` is about to go out: the turn active now, if any, is over for the chat.
    pub(crate) fn begin_turn(&mut self) {
        self.turns.superseded = self.active_turn_id.clone();
    }

    /// Codex answered `turn/start` with the number of the new turn. Returns whether that turn
    /// still runs (a quick one can end before its number is read).
    pub(crate) fn confirm_turn(&mut self, turn_id: &str) -> bool {
        if self.turns.finished.as_deref() == Some(turn_id) {
            return false;
        }
        if self.active_turn_id.is_none() || self.active_turn_id == self.turns.superseded {
            self.active_turn_id = Some(turn_id.to_string());
            self.turn_started_at.get_or_insert_with(Instant::now);
        }
        self.active_turn_id.as_deref() == Some(turn_id)
    }

    /// Stop was pressed. Returns whether a message is on its way that has no turn yet: its sender
    /// sees the Stop and ends it.
    pub(crate) fn note_stop(&mut self) -> bool {
        self.turns.stops += 1;
        self.turns.sending > 0
    }

    /// Whether Stop was pressed since [`Self::begin_send`] returned `stops`.
    pub(crate) fn was_stopped(&self, stops: u64) -> bool {
        self.turns.stops != stops
    }

    /// Nothing runs and nothing is on its way.
    pub(crate) fn is_free(&self) -> bool {
        self.active_turn_id.is_none() && self.turns.sending == 0
    }

    /// The end of a turn that isn't the current one: an older turn's, or one already seen.
    pub(in crate::model::translate) fn is_stale_end(&self, turn_id: Option<&str>) -> bool {
        let Some(turn_id) = turn_id.filter(|id| !id.is_empty()) else {
            return false;
        };
        match self.active_turn_id.as_deref() {
            Some(active) => active != turn_id,
            None => self.turns.finished.as_deref() == Some(turn_id),
        }
    }

    /// The current turn ended. Returns whether the chat is idle now: not when a new turn is
    /// already being started over it.
    pub(in crate::model::translate) fn finish_turn(&mut self, turn_id: Option<&str>) -> bool {
        self.active_turn_id = None;
        self.turn_started_at = None;
        self.retry_attempt = 0;
        let Some(turn_id) = turn_id.filter(|id| !id.is_empty()) else {
            return true;
        };
        self.turns.finished = Some(turn_id.to_string());
        self.turns.sending == 0 || self.turns.superseded.as_deref() != Some(turn_id)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::AgentEvent;
    use serde_json::json;

    fn notify(translator: &mut CodexTranslator, method: &str, turn: &str) -> Vec<AgentEvent> {
        translator.translate_notification(
            method,
            &json!({ "threadId": "main", "turn": { "id": turn, "status": "completed" } }),
        )
    }

    fn translator() -> CodexTranslator {
        let mut translator = CodexTranslator::new();
        translator.set_main_thread_id("main");
        translator
    }

    fn idle(events: &[AgentEvent]) -> bool {
        events.iter().any(|event| matches!(event, AgentEvent::Idle))
    }

    #[test]
    fn the_end_of_an_old_turn_leaves_the_current_one_running() {
        let mut translator = translator();
        notify(&mut translator, "turn/started", "old");
        notify(&mut translator, "turn/started", "new");
        assert!(notify(&mut translator, "turn/completed", "old").is_empty());
        assert_eq!(translator.active_turn_id(), Some("new"));
        assert!(idle(&notify(&mut translator, "turn/completed", "new")));
        // The same end once more changes nothing.
        assert!(notify(&mut translator, "turn/completed", "new").is_empty());
    }

    #[test]
    fn a_turn_ending_while_the_next_starts_does_not_free_the_chat() {
        let mut translator = translator();
        notify(&mut translator, "turn/started", "old");
        translator.begin_send();
        translator.begin_turn();
        assert!(!idle(&notify(&mut translator, "turn/completed", "old")));
        assert!(translator.confirm_turn("new"));
        translator.end_send();
        assert_eq!(translator.active_turn_id(), Some("new"));
        assert!(idle(&notify(&mut translator, "turn/completed", "new")));
    }

    #[test]
    fn a_number_read_late_does_not_bring_back_a_finished_turn() {
        let mut translator = translator();
        translator.begin_send();
        translator.begin_turn();
        notify(&mut translator, "turn/started", "quick");
        // The new turn's own end, before its `turn/start` was answered.
        assert!(idle(&notify(&mut translator, "turn/completed", "quick")));
        assert!(!translator.confirm_turn("quick"));
        translator.end_send();
        assert!(translator.is_free());
    }

    #[test]
    fn the_answer_replaces_the_superseded_turn() {
        let mut translator = translator();
        notify(&mut translator, "turn/started", "old");
        translator.begin_send();
        translator.begin_turn();
        assert!(translator.confirm_turn("new"));
        assert!(notify(&mut translator, "turn/completed", "old").is_empty());
        assert_eq!(translator.active_turn_id(), Some("new"));
    }
}
