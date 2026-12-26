use std::time::Instant;

use crate::model::progress::{ProgressOverride, ProgressQuestion, ProgressState, StepState};

impl ProgressState {
    /// Applies a progress update from an MCP tool or board. When `fresh` is true, replaces previous
    /// override fields; otherwise merges only fields set in `next`.
    pub fn set_override(&mut self, mut next: ProgressOverride, fresh: bool, now: Instant) {
        next.updated_at = Some(now);
        if fresh {
            self.override_data = Some(next);
        } else {
            let current = self
                .override_data
                .get_or_insert_with(ProgressOverride::default);
            if next.kind.is_some() {
                current.kind = next.kind;
            }
            if next.title.is_some() {
                current.title = next.title;
            }
            if next.text.is_some() {
                current.text = next.text;
            }
            if next.side.is_some() {
                current.side = next.side;
            }
            if next.steps.is_some() {
                current.steps = next.steps;
            }
            if next.question.is_some() {
                current.question = next.question;
            }
            if !next.actions.is_empty() {
                current.actions = next.actions;
            }
            current.updated_at = Some(now);
        }
        self.dismissed_turn = None;
        self.last_change = Some(now);
    }

    /// Updates one step by name in the active override.
    pub fn update_step(
        &mut self,
        name: &str,
        state: Option<StepState>,
        note: Option<Option<String>>,
        now: Instant,
    ) {
        let Some(data) = self.override_data.as_mut() else {
            return;
        };
        let Some(steps) = data.steps.as_mut() else {
            return;
        };
        if let Some(step) = steps.iter_mut().find(|step| step.name == name) {
            if let Some(state) = state {
                step.state = state;
            }
            if let Some(note) = note {
                step.note = note;
            }
            data.updated_at = Some(now);
            self.last_change = Some(now);
        }
    }

    /// Sets or clears a board/MCP question on the strip.
    pub fn set_question(&mut self, question: Option<ProgressQuestion>, now: Instant) {
        match question {
            Some(question) => {
                self.answered_custom_ids.remove(&question.id);
                let data = self
                    .override_data
                    .get_or_insert_with(ProgressOverride::default);
                data.question = Some(question);
                data.updated_at = Some(now);
                self.dismissed_turn = None;
                self.last_change = Some(now);
            }
            None => {
                if let Some(data) = self.override_data.as_mut() {
                    data.question = None;
                }
            }
        }
    }

    /// Marks a custom (board/MCP) question as answered and removes it from the strip. Returns
    /// `true` only on the first answer so duplicate clicks can never fire twice.
    pub fn mark_custom_answered(&mut self, id: &str) -> bool {
        if !self.answered_custom_ids.insert(id.to_string()) {
            return false;
        }
        if let Some(data) = self.override_data.as_mut()
            && data.question.as_ref().is_some_and(|q| q.id == id)
        {
            data.question = None;
        }
        self.expanded = false;
        true
    }

    /// Clears the explicit override and collapses the strip.
    pub fn clear_override(&mut self) {
        self.override_data = None;
        self.expanded = false;
    }

    /// The strip shows the session's question `id` now; the drawer opened for one that was answered
    /// (here, with a key or elsewhere) closes.
    pub fn follow_question(&mut self, id: Option<&str>) {
        if self.shown_question.as_deref() == id {
            return;
        }
        if self.shown_question.is_some() {
            self.expanded = false;
        }
        self.shown_question = id.map(str::to_string);
    }

    pub fn is_expanded(&self) -> bool {
        self.expanded
    }

    pub fn set_expanded(&mut self, open: bool) {
        self.expanded = open;
    }

    pub fn toggle_expanded(&mut self) -> bool {
        self.expanded = !self.expanded;
        self.expanded
    }

    /// Dismisses a completed strip for the current turn (clears any override as well).
    pub fn dismiss(&mut self, turn_count: usize) {
        self.override_data = None;
        self.expanded = false;
        self.dismissed_turn = Some(turn_count);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_drawer_closes_once_its_question_is_answered() {
        let mut state = ProgressState::default();
        // Opened for the steps: a question arriving leaves it.
        state.set_expanded(true);
        state.follow_question(Some("q1"));
        assert!(state.is_expanded());
        state.follow_question(Some("q1"));
        assert!(state.is_expanded());
        state.follow_question(None);
        assert!(!state.is_expanded());
        // The next question of the agent starts folded too.
        state.follow_question(Some("q2"));
        state.set_expanded(true);
        state.follow_question(Some("q3"));
        assert!(!state.is_expanded());
    }
}
