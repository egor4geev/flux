//! The words of the cards that Flux itself shows before an agent runs, tests or debugs something
//! ([`ToolApproval`]): the agents' own permission cards look otherwise.

use flux_agent::Pending;
use serde_json::Value;

use crate::api::{ApprovalFact, GrantScope, ToolApproval};
use crate::model::cards::{Choice, Row, visible};
use crate::model::tools::{
    MAX_ANSWER_BYTES, MAX_TEST_TIMEOUT_SECONDS, MAX_VALUE_DEPTH, MAX_WAIT_SECONDS,
    TEST_TIMEOUT_SECONDS, is_debug_tool, is_run_tool,
};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;

/// A card about running, testing or debugging.
pub(crate) fn is_run_card(pending: &Pending) -> bool {
    is_run_tool(&pending.tool) || is_debug_tool(&pending.tool)
}

/// What such a card asks; none — another card.
pub(crate) fn run_title(tool: &str) -> Option<(IconName, &'static str)> {
    Some(match tool {
        "run_execute" => (IconName::Play, tr("The agent asks to run a program")),
        "test_run" => (IconName::Flask, tr("The agent asks to run tests")),
        "debug_launch" => (IconName::Bug, tr("The agent asks to start the debugger")),
        "debug_attach" => (
            IconName::Bug,
            tr("The agent asks to attach the debugger to a program"),
        ),
        "debug_evaluate" => (
            IconName::Bug,
            tr("The agent asks to evaluate an expression"),
        ),
        "debug_set_breakpoint" => (
            IconName::Bug,
            tr("The agent asks for a breakpoint that runs code"),
        ),
        _ => return None,
    })
}

/// The buttons, in the order the number keys take them.
pub(crate) fn run_rows(pending: &Pending) -> Vec<Row> {
    let row = |label: &str, choice: Choice| Row {
        label: label.to_string(),
        choice,
        rare: false,
    };
    let allow = |remember: Vec<Value>| Choice::Allow { remember };
    let mut rows = vec![row(tr("Allow Once"), allow(Vec::new()))];
    if !pending.suppress_always_allow && !pending.suggestions.is_empty() {
        let remember = allow(pending.suggestions.clone());
        rows.push(row(tr("Allow in This Session"), remember));
    }
    rows.push(row(tr("Deny"), Choice::Deny));
    rows
}

/// The name of a fact on the card.
pub(crate) fn fact_label(fact: ApprovalFact) -> &'static str {
    match fact {
        ApprovalFact::Adapter => tr("Debugger"),
        ApprovalFact::Folder => tr("Folder"),
        ApprovalFact::Before => tr("Runs before it"),
        ApprovalFact::Variables => tr("Environment variables"),
        ApprovalFact::Tests => tr("Tests"),
        ApprovalFact::Frame => tr("Stack frame"),
        ApprovalFact::Line => tr("Line"),
        ApprovalFact::Stops => tr("Will be stopped"),
    }
}

/// The lines of the card under what will run: its configuration, the facts and the limits, a name
/// and what it says. What will be stopped isn't among them: it is a warning ([`run_stops`]).
/// `timeout` — the one the call gives its tests.
pub(crate) fn run_facts(
    approval: &ToolApproval,
    timeout: Option<u64>,
) -> Vec<(&'static str, String)> {
    let details = run_details(approval);
    let before = details
        .iter()
        .filter(|(fact, _)| *fact == ApprovalFact::Before);
    let before = before.count();
    let details = details.into_iter();
    let details = details.map(|(fact, text)| (fact_label(fact), text));
    let mut facts: Vec<_> = details.collect();
    let named = matches!(
        approval.tool.as_str(),
        "run_execute" | "test_run" | "debug_launch" | "debug_attach"
    );
    if named && !approval.subject.is_empty() && !approval.code.contains(&approval.subject) {
        facts.insert(before, (tr("Configuration"), visible(&approval.subject)));
    }
    if let Some(limits) = limits(&approval.tool, timeout) {
        facts.push((tr("Limits"), limits));
    }
    facts
}

/// Of the facts, what is a part of what runs: the names and the limits aren't. "Runs before it" is a
/// command too and comes first. What has to stop is apart ([`run_stops`]).
pub(crate) fn run_details(approval: &ToolApproval) -> Vec<(ApprovalFact, String)> {
    let facts = approval.facts.iter();
    let facts = facts.filter(|(fact, _)| *fact != ApprovalFact::Stops);
    let mut facts: Vec<_> = facts.map(|(fact, text)| (*fact, visible(text))).collect();
    facts.sort_by_key(|(fact, _)| *fact != ApprovalFact::Before);
    facts
}

/// What has to stop to make room for it.
pub(crate) fn run_stops(approval: &ToolApproval) -> Option<String> {
    let mut facts = approval.facts.iter();
    let (_, what) = facts.find(|(fact, _)| *fact == ApprovalFact::Stops)?;
    Some(format!(
        "{}: {}",
        fact_label(ApprovalFact::Stops),
        visible(what)
    ))
}

/// What holds of this tool only: a program runs on after the answer, tests are stopped at their own
/// time, values are the expressions' alone.
fn limits(tool: &str, timeout: Option<u64>) -> Option<String> {
    let answer = trf("answer ≤ {0} KB", &[&(MAX_ANSWER_BYTES / 1024)]);
    let parts = match tool {
        "run_execute" | "debug_launch" | "debug_attach" => {
            vec![
                trf("the agent waits up to {0} s", &[&MAX_WAIT_SECONDS]),
                answer,
            ]
        }
        "test_run" => {
            let seconds = timeout
                .unwrap_or(TEST_TIMEOUT_SECONDS)
                .clamp(1, MAX_TEST_TIMEOUT_SECONDS);
            let time = match seconds % 60 {
                0 => trf("stopped after {0} min", &[&(seconds / 60)]),
                _ => trf("stopped after {0} s", &[&seconds]),
            };
            vec![time, answer]
        }
        "debug_evaluate" => vec![
            trf("timeout {0} s", &[&MAX_WAIT_SECONDS]),
            trf("depth ≤ {0}", &[&MAX_VALUE_DEPTH]),
            answer,
        ],
        _ => return None,
    };
    Some(parts.join(" · "))
}

/// What "Allow in This Session" covers, in a sentence.
pub(crate) fn grant_words(scope: &GrantScope) -> String {
    match scope {
        GrantScope::Command => {
            tr("In this session: this command again, as long as it stays the same").to_string()
        }
        GrantScope::Runner(runner) => trf("In this session: any tests with {0}", &[runner]),
        GrantScope::Debugging => {
            tr("In this session: any expressions until this debugging ends").to_string()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::session::SessionOrigin;
    use crate::model::tools::specs_for;
    use flux_agent::PendingKind;
    use serde_json::json;

    fn card(remember: bool) -> Pending {
        Pending {
            id: "1".into(),
            tool_use_id: "step".into(),
            tool: "debug_launch".into(),
            display_name: "Server".into(),
            description: None,
            input: json!({ "command": "node server.js" }),
            kind: PendingKind::Tool,
            suggestions: remember
                .then(|| json!({ "type": "fluxSession" }))
                .into_iter()
                .collect(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: !remember,
            from_agent: false,
        }
    }

    #[test]
    fn the_session_is_offered_only_when_it_can_be_remembered() {
        let labels = |card: &Pending| {
            let rows = run_rows(card).into_iter();
            rows.map(|row| row.label).collect::<Vec<_>>()
        };
        assert_eq!(
            labels(&card(true)),
            ["Allow Once", "Allow in This Session", "Deny"]
        );
        assert_eq!(labels(&card(false)), ["Allow Once", "Deny"]);
    }

    fn approval(tool: &str, facts: Vec<(ApprovalFact, String)>) -> ToolApproval {
        ToolApproval {
            tool: tool.into(),
            subject: "Server".into(),
            code: "node server.js".into(),
            facts,
            grant: None,
        }
    }

    #[test]
    fn a_card_tells_only_the_limits_of_its_tool() {
        let last = |tool: &str, timeout| run_facts(&approval(tool, vec![]), timeout).pop();
        let said = |tool: &str, timeout| last(tool, timeout).map(|(_, text)| text);
        assert_eq!(
            said("debug_evaluate", None).as_deref(),
            Some("timeout 30 s · depth ≤ 3 · answer ≤ 16 KB")
        );
        assert_eq!(
            said("run_execute", None).as_deref(),
            Some("the agent waits up to 30 s · answer ≤ 16 KB")
        );
        assert_eq!(
            said("test_run", None).as_deref(),
            Some("stopped after 10 min · answer ≤ 16 KB")
        );
        assert_eq!(
            said("test_run", Some(45)).as_deref(),
            Some("stopped after 45 s · answer ≤ 16 KB")
        );
        assert_eq!(said("debug_set_breakpoint", None), None);
    }

    #[test]
    fn what_stops_is_a_warning_and_nothing_unseen_hides_in_the_facts() {
        let card = approval(
            "debug_launch",
            vec![
                (ApprovalFact::Folder, "web\u{202e}".into()),
                (ApprovalFact::Stops, "Server".into()),
                (ApprovalFact::Before, "npm run build".into()),
            ],
        );
        let facts = run_facts(&card, None);
        assert_eq!(facts[0], ("Runs before it", "npm run build".to_string()));
        assert_eq!(facts[1], ("Configuration", "Server".to_string()));
        assert_eq!(facts[2], ("Folder", "web⟨U+202E⟩".to_string()));
        assert_eq!(facts.len(), 4);
        assert_eq!(run_stops(&card).as_deref(), Some("Will be stopped: Server"));
    }

    #[test]
    fn every_tool_that_asks_has_its_question() {
        for tool in [
            "run_execute",
            "test_run",
            "debug_launch",
            "debug_attach",
            "debug_evaluate",
            "debug_set_breakpoint",
        ] {
            assert!(run_title(tool).is_some(), "{tool}");
            let specs = specs_for(&SessionOrigin::User);
            assert!(specs.iter().any(|spec| spec.name == tool), "{tool}");
        }
        assert!(run_title("Bash").is_none());
    }
}
