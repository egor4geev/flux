use std::path::Path;

use flux_agent::Answer;
use flux_agent::session::{Pending, PendingKind};

use crate::model::cards::{Choice, Decision, feedback_of, file_name, rows, tool_details};
use crate::model::transcript::first_line;
use flux_base::i18n::tr;

/// What the conversation says of an answered permission or plan. The agent's questions come back
/// with their answers by themselves.
pub(crate) fn decision(pending: &Pending, answer: &Answer, cwd: &Path) -> Option<Decision> {
    let subject = match &pending.kind {
        PendingKind::Edit(proposal) => file_name(&proposal.path),
        PendingKind::Tool => {
            let (code, _) = tool_details(pending, cwd);
            code.filter(|_| !pending.tool.starts_with("mcp__"))
                .map_or_else(|| pending.display_name.clone(), |code| first_line(&code))
        }
        PendingKind::Plan { .. } => String::new(),
        PendingKind::Questions(_) => return None,
    };
    let (allowed, note) = match answer {
        Answer::Allow { remember } => {
            let label = rows(pending, cwd)
                .into_iter()
                .find_map(|row| match row.choice {
                    Choice::Allow {
                        remember: row_keeps,
                    } if !remember.is_empty() => (row_keeps == *remember).then_some(row.label),
                    _ => None,
                });
            (true, label)
        }
        Answer::Deny { message, .. } | Answer::KeepPlanning(message) => {
            (false, feedback_of(message).map(str::to_string))
        }
        Answer::ApprovePlan { accept_edits: true } => (
            true,
            Some(tr("edits are accepted without questions").to_string()),
        ),
        _ => (true, None),
    };
    Some(Decision {
        allowed,
        subject,
        note,
    })
}

impl Decision {
    /// "Allowed · cargo update · …", "Declined · cargo update · “use pnpm”".
    pub(crate) fn label(&self) -> String {
        let how = match self.allowed {
            true => tr("Allowed"),
            false => tr("Declined"),
        };
        let mut parts = vec![how.to_string(), self.subject.clone()];
        parts.extend(self.note.as_ref().map(|note| match self.allowed {
            true => note.clone(),
            false => format!("«{note}»"),
        }));
        parts.retain(|part| !part.is_empty());
        parts.join(" · ")
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;
    use crate::model::cards::deny;

    fn command() -> Pending {
        let suggestion = json!({"type": "addRules", "behavior": "allow", "destination": "localSettings",
            "rules": [{"toolName": "Bash", "ruleContent": "cargo update:*"}]});
        Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: "Bash".into(),
            display_name: "Bash".into(),
            description: None,
            input: json!({"command": "cargo update -p serde"}),
            kind: PendingKind::Tool,
            suggestions: vec![suggestion],
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        }
    }

    #[test]
    fn an_answered_permission_says_what_was_decided() {
        let pending = command();
        let label = |answer: Answer| {
            decision(&pending, &answer, Path::new("/p"))
                .unwrap()
                .label()
        };
        let once = Answer::Allow {
            remember: Vec::new(),
        };
        assert_eq!(label(once), "Allowed · cargo update -p serde");
        let kept = Answer::Allow {
            remember: pending.suggestions.clone(),
        };
        assert_eq!(
            label(kept),
            "Allowed · cargo update -p serde · Always allow “cargo update” in this project"
        );
        assert_eq!(label(deny("")), "Declined · cargo update -p serde");
        assert_eq!(
            label(deny("use pnpm")),
            "Declined · cargo update -p serde · «use pnpm»"
        );
    }

    #[test]
    fn a_plan_remembers_how_it_was_approved() {
        let mut plan = command();
        plan.kind = PendingKind::Plan {
            plan: "1. Read".into(),
            path: None,
        };
        let note = |answer: Answer| decision(&plan, &answer, Path::new("/p")).unwrap().note;
        let approved = |accept_edits| Answer::ApprovePlan { accept_edits };
        assert_eq!(note(approved(false)), None);
        assert!(note(approved(true)).is_some());
        assert_eq!(
            note(crate::model::cards::keep_planning("add a test")).as_deref(),
            Some("add a test")
        );
        plan.kind = PendingKind::Questions(Vec::new());
        assert_eq!(decision(&plan, &approved(false), Path::new("/p")), None);
    }
}
