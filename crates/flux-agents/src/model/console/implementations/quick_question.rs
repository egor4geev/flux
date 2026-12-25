use std::collections::HashMap;

use flux_agent::session::Question;
use flux_agent::{Pending, PendingKind};

use crate::model::console::{Picks, QuickQuestion};

impl QuickQuestion {
    pub(crate) fn current(&self) -> &Question {
        &self.questions[self.step]
    }
}

/// An option's label and whether the agent recommends it: it says so at the label's end.
pub(crate) fn option_label(label: &str) -> (&str, bool) {
    match label.trim_end().strip_suffix("(Recommended)") {
        Some(label) => (label.trim_end(), true),
        None => (label, false),
    }
}

/// Reads the pending question and picks on the app thread before rendering or answering.
/// The session's question card as the console offers it: its questions, the current step and
/// what is picked on it.
pub(crate) fn quick_question(
    pending: &Pending,
    picks: &HashMap<String, Picks>,
) -> Option<QuickQuestion> {
    let PendingKind::Questions(questions) = &pending.kind else {
        return None;
    };
    if questions.is_empty() {
        return None;
    }
    let picks = picks.get(&pending.id);
    let step = picks.map_or(0, |picks| picks.step).min(questions.len() - 1);
    Some(QuickQuestion {
        request: pending.id.clone(),
        questions: questions.clone(),
        step,
        chosen: picks
            .and_then(|picks| picks.chosen.get(step).cloned())
            .unwrap_or_default(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_recommended_option_is_told_by_its_label() {
        assert_eq!(
            option_label("Only Graphite (Recommended)"),
            ("Only Graphite", true)
        );
        assert_eq!(option_label("All themes"), ("All themes", false));
    }

    #[test]
    fn the_card_clamps_the_step_and_keeps_its_picks() {
        let question = Question {
            question: "Which files?".into(),
            header: String::new(),
            options: vec![],
            multi_select: true,
        };
        let mut pending = Pending {
            id: "request".into(),
            tool_use_id: String::new(),
            tool: String::new(),
            display_name: String::new(),
            description: None,
            input: serde_json::Value::Null,
            kind: PendingKind::Questions(vec![]),
            suggestions: vec![],
            permission_options: vec![],
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        };
        let mut picks = Picks::new(2);
        picks.step = 1;
        picks.chosen[0].push(0);
        let answers = HashMap::from([(pending.id.clone(), picks)]);
        assert!(quick_question(&pending, &answers).is_none());
        pending.kind = PendingKind::Questions(vec![question.clone()]);
        let card = quick_question(&pending, &answers).unwrap();
        assert_eq!(card.current(), &question);
        assert_eq!(card.step, 0);
        assert_eq!(card.chosen, [0]);
    }
}
