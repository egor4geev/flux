//! Claude's control-response builders: the answer to `can_use_tool`, the edited path of a
//! `PostToolUse` hook, the note about an edit the user changed.

use std::path::PathBuf;

use flux_agent::edits;
use flux_agent::session::{Answer, Pending, PendingKind};
use serde_json::{Value, json};

/// A user's modified edit up to this size is sent to Claude verbatim; longer ones send a note.
const MODIFIED_EDIT_TEXT_LIMIT: usize = 6_000;

/// Formats the `can_use_tool` response JSON for a [`Pending`] request and [`Answer`].
pub fn permission_response(pending: &Pending, answer: &Answer) -> Value {
    let allow = |input: Value, remember: &[Value]| {
        let mut response = json!({ "behavior": "allow", "updatedInput": input });
        if !remember.is_empty() {
            response["updatedPermissions"] = Value::from(remember.to_vec());
        }
        response
    };
    match answer {
        Answer::Allow { remember } => allow(pending.input.clone(), remember),
        Answer::Deny { message, interrupt } => {
            let mut response = json!({ "behavior": "deny", "message": message });
            if *interrupt {
                response["interrupt"] = Value::Bool(true);
            }
            response
        }
        Answer::Edit { text, remember } => {
            let (original, proposed) = match &pending.kind {
                PendingKind::Edit(proposal) => (
                    proposal.original.as_deref(),
                    proposal.proposed.as_deref().ok(),
                ),
                _ => (None, None),
            };
            let input =
                edits::updated_input(&pending.tool, &pending.input, original, proposed, text);
            allow(input, remember)
        }
        Answer::Answers(answers) => {
            let mut input = pending.input.clone();
            let mut map = serde_json::Map::new();
            for (question, answer) in answers {
                let joined = match map.get(question).and_then(Value::as_str) {
                    Some(previous) => format!("{previous}, {answer}"),
                    None => answer.clone(),
                };
                map.insert(question.clone(), Value::from(joined));
            }
            input["answers"] = Value::Object(map);
            allow(input, &[])
        }
        Answer::ApprovePlan { accept_edits } => {
            let remember = if *accept_edits {
                vec![json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" })]
            } else {
                Vec::new()
            };
            allow(pending.input.clone(), &remember)
        }
        Answer::KeepPlanning(feedback) => json!({ "behavior": "deny", "message": feedback }),
        Answer::ChooseOption { .. } => allow(pending.input.clone(), &[]),
    }
}

/// Extracts the edited file path from a `PostToolUse` hook payload.
pub fn edited_path(input: &Value) -> Option<PathBuf> {
    if input["hook_event_name"] != "PostToolUse"
        || !matches!(
            input["tool_name"].as_str(),
            Some("Edit" | "MultiEdit" | "Write")
        )
    {
        return None;
    }
    input["tool_input"]["file_path"]
        .as_str()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

pub(in crate::model::translate) fn modified_edit_note(
    path: &std::path::Path,
    text: &str,
) -> String {
    let path = path.display();
    if text.len() <= MODIFIED_EDIT_TEXT_LIMIT {
        format!(
            "The user changed your edit of {path} before it was applied, so the file does NOT \
             contain your proposed text. This is the file as it is now:\n\n```\n{text}\n```"
        )
    } else {
        format!(
            "The user changed your edit of {path} before it was applied, so the file does NOT \
             contain your proposed text. Read the file again before relying on its content."
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn multi_select_answers_are_joined() {
        let pending = Pending {
            id: "r".into(),
            tool_use_id: "t".into(),
            tool: "AskUserQuestion".into(),
            display_name: "AskUserQuestion".into(),
            description: None,
            input: json!({ "questions": [] }),
            kind: PendingKind::Questions(Vec::new()),
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        };
        let answer = Answer::Answers(vec![
            ("Which?".into(), "A".into()),
            ("Which?".into(), "B".into()),
            ("Color?".into(), "Red".into()),
        ]);
        let response = permission_response(&pending, &answer);
        assert_eq!(response["updatedInput"]["answers"]["Which?"], "A, B");
        assert_eq!(response["updatedInput"]["answers"]["Color?"], "Red");
    }
}
