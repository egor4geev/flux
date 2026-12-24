use flux_agent::Answer;
use flux_agent::session::{Pending, PendingKind};

use crate::model::cards::{Reply, ReplyKind, deny, keep_planning};

/// What a message answers while `pending` waits; `step` — the question on screen among those of
/// one call, `asked` — the user chose to write the answer.
pub(crate) fn reply_to(pending: &Pending, step: usize, asked: bool) -> Reply {
    let (kind, question) = match &pending.kind {
        PendingKind::Tool | PendingKind::Edit(_) => (ReplyKind::Permission, String::new()),
        PendingKind::Plan { .. } => (ReplyKind::Plan, String::new()),
        PendingKind::Questions(questions) => {
            let step = step.min(questions.len().saturating_sub(1));
            let question = questions
                .get(step)
                .map(|question| question.question.clone());
            (ReplyKind::Question, question.unwrap_or_default())
        }
    };
    Reply {
        id: pending.id.clone(),
        kind,
        question,
        asked,
    }
}

/// The answer a message gives to a permission or a plan; the answers to questions are gathered
/// step by step, so a message is only one of them.
pub(crate) fn message_answer(kind: ReplyKind, text: &str) -> Option<Answer> {
    match kind {
        ReplyKind::Permission => Some(deny(text)),
        ReplyKind::Plan => Some(keep_planning(text)),
        ReplyKind::Question => None,
    }
}

#[cfg(test)]
mod tests {
    use flux_agent::session::Question;
    use serde_json::json;

    use super::*;

    fn pending(kind: PendingKind) -> Pending {
        Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: "Bash".into(),
            display_name: "Bash".into(),
            description: None,
            input: json!({}),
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

    fn question(text: &str) -> Question {
        Question {
            question: text.into(),
            header: String::new(),
            options: Vec::new(),
            multi_select: false,
        }
    }

    #[test]
    fn a_message_answers_the_question_on_screen() {
        let ask = pending(PendingKind::Questions(vec![
            question("Which?"),
            question("Why?"),
        ]));
        let reply = reply_to(&ask, 1, true);
        assert_eq!((reply.kind, reply.asked), (ReplyKind::Question, true));
        assert_eq!(reply.question, "Why?");
        // Past the last question the last one stands.
        assert_eq!(reply_to(&ask, 7, false).question, "Why?");
        assert_eq!(message_answer(ReplyKind::Question, "Both"), None);
    }

    #[test]
    fn a_message_declines_a_call_and_goes_on_planning() {
        let reply = reply_to(&pending(PendingKind::Tool), 0, false);
        assert_eq!(reply.kind, ReplyKind::Permission);
        assert_eq!(message_answer(reply.kind, "Use cp"), Some(deny("Use cp")));
        let plan = PendingKind::Plan {
            plan: "1. Read".into(),
            path: None,
        };
        assert_eq!(reply_to(&pending(plan), 0, false).kind, ReplyKind::Plan);
        assert_eq!(
            message_answer(ReplyKind::Plan, "Add a test"),
            Some(keep_planning("Add a test"))
        );
    }
}
