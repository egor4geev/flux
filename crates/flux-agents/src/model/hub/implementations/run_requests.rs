//! Flux's own question about running or debugging, for a phone: the person there has nothing but
//! this text to decide by, so it is whole, or there is nothing to allow.

use flux_agent::{Answer, Pending, Session};
use flux_plugin::claude_remote::{
    PermissionRequest, RemoteAnswer, RemoteQuestion, RemoteRequest, RequestKind,
};

use crate::api::ToolApproval;
use crate::model::cards::{
    Choice, deny, grant_words, may_allow, rows, run_facts, run_stops, run_title, visible,
};
use crate::model::hub::{flux_answer, remote_request};
use crate::session::AgentSession;
use flux_base::i18n::tr;

/// So much of a subject the bot shows, in characters; it cuts the rest without a word.
const SHOWN_CHARS: usize = 1000;

/// The session's request as a plugin sees it.
pub(in crate::model::hub) fn request_shown(
    session: &AgentSession,
    request: &str,
    agent_name: &str,
) -> Option<RemoteRequest> {
    let model = session.model();
    let pending = model.pending(request)?;
    let mut shown = remote_request(pending, &model.info.cwd, agent_name);
    if let Some(approval) = session.approval(request) {
        shown.kind = run_request(model, pending, approval);
    }
    Some(shown)
}

/// A plugin's answer to the request as the card would give it.
pub(in crate::model::hub) fn answer_to(
    session: &AgentSession,
    request: &str,
    answer: RemoteAnswer,
) -> Result<Answer, String> {
    let pending = session.model().pending(request);
    let pending = pending.ok_or_else(|| "The request is gone".to_string())?;
    let approval = session.approval(request);
    approval
        .and_then(|approval| answer_of_long(session.model(), pending, approval, &answer))
        .unwrap_or_else(|| flux_answer(pending, answer))
}

/// What the card says under its title: the code, the facts, what stops, what the session's answer
/// covers.
fn whole_text(model: &Session, pending: &Pending, approval: &ToolApproval) -> String {
    let step = model.tool(&pending.tool_use_id);
    let timeout = step.and_then(|step| step.input["timeout_seconds"].as_u64());
    let mut lines = vec![visible(approval.code.trim_end()), String::new()];
    let facts = run_facts(approval, timeout).into_iter();
    lines.extend(facts.map(|(name, value)| format!("{name}: {value}")));
    lines.extend(run_stops(approval));
    let grant = approval.grant.as_ref();
    let grant = grant.filter(|_| !pending.suppress_always_allow);
    lines.extend(grant.map(|grant| visible(&grant_words(&grant.scope))));
    lines.join("\n").trim_end().to_string()
}

/// The request as a plugin sees it. One that doesn't fit whole is a question with "Deny" for its
/// only answer: it says where to see and allow it.
fn run_request(model: &Session, pending: &Pending, approval: &ToolApproval) -> RequestKind {
    let title = run_title(&approval.tool).map_or("", |(_, title)| title);
    let text = whole_text(model, pending, approval);
    if !may_allow([(text.chars().count(), SHOWN_CHARS)]) {
        return RequestKind::Questions(vec![RemoteQuestion {
            question: format!(
                "{title}. {}",
                tr("What it runs doesn't fit here whole, so it can only be allowed in Flux.")
            ),
            header: String::new(),
            options: vec![(tr("Deny").to_string(), String::new())],
            multi_select: false,
        }]);
    }
    let rows = rows(pending, &model.info.cwd).into_iter();
    let kept = rows.filter_map(|row| match row.choice {
        Choice::Allow { remember } => {
            let known = pending.suggestions.iter();
            let index = known
                .enumerate()
                .find(|(_, it)| remember.first() == Some(it));
            index.map(|(index, _)| (index.to_string(), row.label))
        }
        _ => None,
    });
    RequestKind::Permission(PermissionRequest {
        title: title.to_string(),
        tool: approval.tool.clone(),
        subject: Some(text),
        diff: None,
        choices: kept.collect(),
    })
}

/// The answer to a request sent as "Deny" only; `None` — it was sent whole, any answer goes the
/// usual way.
fn answer_of_long(
    model: &Session,
    pending: &Pending,
    approval: &ToolApproval,
    answer: &RemoteAnswer,
) -> Option<Result<Answer, String>> {
    let long = matches!(
        run_request(model, pending, approval),
        RequestKind::Questions(_)
    );
    long.then(|| match answer {
        RemoteAnswer::Deny { message } => Ok(deny(message)),
        RemoteAnswer::Answers(said) => {
            let words = said.concat().join(", ");
            Ok(deny(if words == tr("Deny") { "" } else { &words }))
        }
        _ => Err("The command doesn't fit a phone whole: allow it in Flux".into()),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::ApprovalFact;
    use flux_agent::{AgentId, PendingKind};
    use serde_json::json;

    fn asked(code: &str, variables: usize) -> (Session, Pending, ToolApproval) {
        let model = Session::new(AgentId::from("claude"), Default::default());
        let pending = Pending {
            id: "r1".into(),
            tool_use_id: "t1".into(),
            tool: "run_execute".into(),
            display_name: "Server".into(),
            description: None,
            input: json!({ "command": code }),
            kind: PendingKind::Tool,
            suggestions: vec![json!({ "type": "fluxSession" })],
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        };
        let list: Vec<_> = (0..variables).map(|n| format!("LONG_NAME_{n}")).collect();
        let approval = ToolApproval {
            tool: "run_execute".into(),
            subject: "Server".into(),
            code: code.into(),
            facts: vec![(ApprovalFact::Variables, list.join(", "))],
            grant: None,
        };
        (model, pending, approval)
    }

    #[test]
    fn a_phone_shows_the_code_and_the_facts_before_the_answer() {
        let (model, pending, approval) = asked("node \u{202e}web.js", 3);
        let RequestKind::Permission(asked) = run_request(&model, &pending, &approval) else {
            panic!("a permission");
        };
        let text = asked.subject.unwrap();
        assert!(
            text.contains("⟨U+202E⟩") && text.contains("LONG_NAME_2"),
            "{text}"
        );
        assert_eq!(
            asked.choices,
            [("0".to_string(), "Allow in This Session".to_string())]
        );
        let allow = RemoteAnswer::Allow { choice: None };
        assert!(answer_of_long(&model, &pending, &approval, &allow).is_none());
    }

    #[test]
    fn what_does_not_fit_cannot_be_allowed_from_a_phone() {
        for (code, variables) in [("я".repeat(1001), 0), ("node web.js".to_string(), 90)] {
            let (model, pending, approval) = asked(&code, variables);
            let RequestKind::Questions(asked) = run_request(&model, &pending, &approval) else {
                panic!("a question");
            };
            assert_eq!(asked[0].options.len(), 1);
            let answered = |answer| answer_of_long(&model, &pending, &approval, &answer).unwrap();
            assert!(answered(RemoteAnswer::Allow { choice: None }).is_err());
            let no = RemoteAnswer::Answers(vec![vec!["Deny".into()]]);
            assert_eq!(answered(no), Ok(deny("")));
            let words = RemoteAnswer::Answers(vec![vec!["use pnpm".into()]]);
            assert_eq!(answered(words), Ok(deny("use pnpm")));
        }
    }
}
