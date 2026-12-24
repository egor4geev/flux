use flux_agent::{Answer, session::Question};

/// What Claude is told when the user denies without saying what to do instead: the turn stops.
const DENY_AND_STOP: &str =
    "The user rejected this action. Stop and wait for the user to tell you how to proceed.";

const KEEP_PLANNING: &str = "The user doesn't approve the plan yet: keep planning.";

/// What comes before the user's own words in a refusal and in a plan sent back.
const DENY_SAID: &str = "The user rejected this action and said: ";

const KEEP_PLANNING_SAID: &str = "Keep planning. The user said: ";

pub(crate) const DECLINED: &str = "The user declined to answer the questions.";

// --- Answers ---

/// Claude's questions as answered: the question's text → the chosen labels (", " between several)
/// and the "Other" text.
pub(crate) fn question_answers(
    questions: &[Question],
    chosen: &[Vec<usize>],
    other: &[String],
) -> Vec<(String, String)> {
    questions
        .iter()
        .enumerate()
        .map(|(index, question)| {
            let mut parts: Vec<String> = chosen
                .get(index)
                .into_iter()
                .flatten()
                .filter_map(|option| question.options.get(*option))
                .map(|option| option.label.clone())
                .collect();
            if let Some(text) = other
                .get(index)
                .map(|text| text.trim())
                .filter(|t| !t.is_empty())
            {
                parts.push(text.to_string());
            }
            (question.question.clone(), parts.join(", "))
        })
        .collect()
}

/// The deny answer for what the user wrote: their words go to Claude, which goes on; nothing
/// written — the turn stops, as Esc in the CLI.
pub(crate) fn deny(feedback: &str) -> Answer {
    let feedback = feedback.trim();
    if feedback.is_empty() {
        Answer::Deny {
            message: DENY_AND_STOP.to_string(),
            interrupt: true,
        }
    } else {
        Answer::Deny {
            message: format!("{DENY_SAID}{feedback}"),
            interrupt: false,
        }
    }
}

pub(crate) fn keep_planning(feedback: &str) -> Answer {
    let feedback = feedback.trim();
    if feedback.is_empty() {
        Answer::KeepPlanning(KEEP_PLANNING.to_string())
    } else {
        Answer::KeepPlanning(format!("{KEEP_PLANNING_SAID}{feedback}"))
    }
}

/// The user's own words in what the agent was told of a refusal ([`deny`], [`keep_planning`]).
pub(crate) fn feedback_of(message: &str) -> Option<&str> {
    let message = message.trim();
    let message = message.strip_prefix("Error: ").unwrap_or(message);
    message
        .strip_prefix(DENY_SAID)
        .or_else(|| message.strip_prefix(KEEP_PLANNING_SAID))
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::session::QuestionOption;

    #[test]
    fn answers_join_several_labels() {
        let option = |label: &str| QuestionOption {
            value: label.into(),
            label: label.into(),
            description: String::new(),
            preview: None,
        };
        let questions = vec![
            Question {
                question: "Color?".into(),
                header: "Color".into(),
                options: vec![option("Red"), option("Green")],
                multi_select: false,
            },
            Question {
                question: "Sizes?".into(),
                header: "Size".into(),
                options: vec![option("S"), option("M"), option("L")],
                multi_select: true,
            },
        ];
        let answers = question_answers(
            &questions,
            &[vec![1], vec![0, 2]],
            &[String::new(), "XL".into()],
        );
        assert_eq!(
            answers,
            vec![
                ("Color?".to_string(), "Green".to_string()),
                ("Sizes?".to_string(), "S, L, XL".to_string()),
            ]
        );
    }

    #[test]
    fn deny_without_words_stops_the_turn() {
        assert!(matches!(
            deny("  "),
            Answer::Deny {
                interrupt: true,
                ..
            }
        ));
        match deny("use cargo") {
            Answer::Deny { message, interrupt } => {
                assert!(!interrupt);
                assert!(message.ends_with("use cargo"));
            }
            other => panic!("{other:?}"),
        }
        assert!(matches!(keep_planning(""), Answer::KeepPlanning(text) if text == KEEP_PLANNING));
    }
}
