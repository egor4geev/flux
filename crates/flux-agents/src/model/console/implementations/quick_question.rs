use std::collections::HashMap;

use flux_agent::session::Question;
use flux_agent::{Pending, PendingKind};

use crate::model::console::{Picks, QuickQuestion};

const RECOMMENDED_TAG: &str = "(recommended)";

impl QuickQuestion {
    pub(crate) fn current(&self) -> &Question {
        &self.questions[self.step]
    }
}

/// An option's display label and whether the agent explicitly marked it recommended (either as a
/// leading prefix like `(Recommended) ...` or a trailing suffix like `... (Recommended)`).
/// Never invents a recommendation when the marker is absent, and never strips the entire label.
pub(crate) fn option_label(label: &str) -> (&str, bool) {
    let trimmed = label.trim();
    if let Some(rest) = strip_recommended_prefix(trimmed) {
        return (rest, true);
    }
    if let Some(rest) = strip_recommended_suffix(trimmed) {
        return (rest, true);
    }
    (label, false)
}

/// Removes raw `(Recommended)` prefixes/suffixes from a formatted (possibly comma-joined) answer
/// string for display in transcripts and answered-question summaries, without mutating the wire
/// value sent to the agent.
pub(crate) fn strip_recommended_markers(answer: &str) -> String {
    if !answer.contains('(') {
        return answer.to_string();
    }
    answer
        .split(", ")
        .map(|part| option_label(part).0)
        .collect::<Vec<_>>()
        .join(", ")
}

fn strip_recommended_prefix(text: &str) -> Option<&str> {
    let prefix = text.get(..RECOMMENDED_TAG.len())?;
    if !prefix.eq_ignore_ascii_case(RECOMMENDED_TAG) {
        return None;
    }
    let rest = text[RECOMMENDED_TAG.len()..].trim_start();
    let rest = rest
        .strip_prefix(':')
        .or_else(|| rest.strip_prefix('—'))
        .or_else(|| rest.strip_prefix('-'))
        .map(str::trim_start)
        .unwrap_or(rest);
    (!rest.is_empty()).then_some(rest)
}

fn strip_recommended_suffix(text: &str) -> Option<&str> {
    let start = text.len().checked_sub(RECOMMENDED_TAG.len())?;
    let suffix = text.get(start..)?;
    if !suffix.eq_ignore_ascii_case(RECOMMENDED_TAG) {
        return None;
    }
    let rest = text[..start].trim_end();
    let rest = rest
        .strip_suffix('—')
        .or_else(|| rest.strip_suffix('-'))
        .map(str::trim_end)
        .unwrap_or(rest);
    (!rest.is_empty()).then_some(rest)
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
    fn the_recommended_option_is_told_by_its_prefix_or_suffix() {
        assert_eq!(
            option_label("Only Graphite (Recommended)"),
            ("Only Graphite", true)
        );
        assert_eq!(
            option_label(
                "(Recommended) Нативное macOS-приложение (Autopigger.app на SwiftUI) рядом с проектом"
            ),
            (
                "Нативное macOS-приложение (Autopigger.app на SwiftUI) рядом с проектом",
                true
            )
        );
        assert_eq!(
            option_label("(recommended): SwiftUI app"),
            ("SwiftUI app", true)
        );
        assert_eq!(option_label("All themes"), ("All themes", false));
        assert_eq!(option_label("(Recommended)"), ("(Recommended)", false));
        assert_eq!(
            strip_recommended_markers("(Recommended) Alpha, Beta (Recommended), Gamma"),
            "Alpha, Beta, Gamma"
        );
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
