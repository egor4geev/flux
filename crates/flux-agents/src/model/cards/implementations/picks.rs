//! Which answer is recommended, and the way through several questions.

use std::time::Instant;

use flux_agent::session::{Pending, PendingKind, Question};

use crate::model::cards::{CardState, Choice, Row};
use crate::model::console::option_label;

/// The options of `question` the agent recommends (it marks their labels).
pub(crate) fn recommended_options(question: &Question) -> Vec<usize> {
    let marked = |(index, option): (usize, &flux_agent::session::QuestionOption)| {
        option_label(&option.label).1.then_some(index)
    };
    question
        .options
        .iter()
        .enumerate()
        .filter_map(marked)
        .collect()
}

/// The button in accent on a permission, an edit or a plan: the first, or the refusal where the
/// agent says so.
pub(crate) fn recommended_row(pending: &Pending, rows: &[Row]) -> usize {
    rows.iter()
        .position(|row| pending.default_to_no && row.choice == Choice::Deny)
        .unwrap_or(0)
}

/// What the keys start on: the recommended answer, else the first one.
pub(crate) fn first_highlight(pending: &Pending, rows: &[Row], step: usize) -> usize {
    match &pending.kind {
        PendingKind::Questions(questions) => questions
            .get(step)
            .and_then(|question| recommended_options(question).first().copied())
            .unwrap_or(0),
        _ => recommended_row(pending, rows),
    }
}

impl CardState {
    /// The question `step` has an answer.
    pub(crate) fn answered(&self, step: usize) -> bool {
        self.chosen
            .get(step)
            .is_some_and(|chosen| !chosen.is_empty())
            || self
                .other
                .get(step)
                .is_some_and(|text| !text.trim().is_empty())
    }

    /// Goes on from the answered question on screen, back to where the user was if they changed an
    /// earlier one; `false` — it was the last of `count`.
    pub(crate) fn go_on(&mut self, count: usize) -> bool {
        let next = match self.step < self.reached {
            true => self.reached,
            false => self.step + 1,
        };
        if next >= count {
            return false;
        }
        self.show(next);
        true
    }

    /// The question `step` on screen; the keys' place on it is the caller's.
    pub(crate) fn show(&mut self, step: usize) {
        self.step = step;
        self.reached = self.reached.max(step);
        self.shown = Some(Instant::now());
    }

    /// An option taken: the only answer, or one more (or less) of several. The user's own words
    /// give way to it.
    pub(crate) fn pick(&mut self, option: usize, several: bool) {
        let Some(chosen) = self.chosen.get_mut(self.step) else {
            return;
        };
        match chosen.iter().position(|chosen| *chosen == option) {
            Some(position) if several => {
                chosen.remove(position);
            }
            _ if several => {
                chosen.push(option);
                chosen.sort_unstable();
            }
            _ => *chosen = vec![option],
        }
        if let Some(other) = self.other.get_mut(self.step) {
            other.clear();
        }
    }
}

#[cfg(test)]
mod tests {
    use flux_agent::session::QuestionOption;
    use std::path::Path;

    use super::*;
    use crate::model::cards::{new_card, rows};
    use serde_json::json;

    fn question(options: &[&str], multi_select: bool) -> Question {
        Question {
            question: "Which?".into(),
            header: String::new(),
            options: options
                .iter()
                .map(|label| QuestionOption {
                    label: label.to_string(),
                    description: String::new(),
                    preview: None,
                    value: String::new(),
                })
                .collect(),
            multi_select,
        }
    }

    fn pending(kind: PendingKind) -> Pending {
        Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: "Bash".into(),
            display_name: "Bash".into(),
            description: None,
            input: json!({"command": "ls"}),
            kind,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        }
    }

    #[test]
    fn the_keys_start_on_the_recommended_answer() {
        let ask = pending(PendingKind::Questions(vec![
            question(&["Heap", "Memory (Recommended)"], false),
            question(
                &["(Recommended) Cache", "Code", "Limit (Recommended)"],
                true,
            ),
            question(&["Yes", "No"], false),
        ]));
        let first = |step| first_highlight(&ask, &[], step);
        assert_eq!((first(0), first(1), first(2)), (1, 0, 0));
        // Neither single-select nor multi-select pre-selects answers for the user.
        let card = new_card(&ask);
        assert_eq!(card.chosen, [Vec::<usize>::new(), vec![], vec![]]);
        assert_eq!(card.highlighted, 1);
        assert_eq!(
            recommended_options(&question(&["Yes", "No"], false)),
            Vec::<usize>::new()
        );
        assert_eq!(
            recommended_options(&question(&["(Recommended) A", "B (Recommended)"], true)),
            vec![0, 1]
        );
    }

    #[test]
    fn a_refusal_the_agent_prefers_is_the_recommended_one() {
        let mut call = pending(PendingKind::Tool);
        let index = |call: &Pending| recommended_row(call, &rows(call, Path::new("/p")));
        assert_eq!(index(&call), 0);
        call.default_to_no = true;
        assert_eq!(index(&call), 1);
        assert_eq!(new_card(&call).highlighted, 1);
    }

    #[test]
    fn a_changed_answer_returns_to_the_question_left() {
        let mut card = CardState {
            chosen: vec![Vec::new(); 3],
            other: vec![String::new(); 3],
            ..Default::default()
        };
        card.pick(1, false);
        assert!(card.answered(0) && card.go_on(3));
        card.other[1] = "Both".into();
        assert!(card.answered(1) && card.go_on(3));
        assert_eq!((card.step, card.answered(2)), (2, false));
        card.show(0);
        card.pick(0, false);
        assert_eq!(card.chosen[0], [0]);
        assert!(card.go_on(3));
        assert_eq!(card.step, 2);
        card.pick(2, true);
        card.pick(0, true);
        assert_eq!(card.chosen[2], [0, 2]);
        card.pick(2, true);
        assert_eq!(card.chosen[2], [0]);
        assert!(!card.go_on(3), "the last one: the answers go");
    }
}
