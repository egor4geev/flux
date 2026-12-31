//! The words of the cards that Flux itself shows before an agent runs, tests or debugs something
//! ([`ToolApproval`]): the agents' own permission cards look otherwise.

use flux_agent::Pending;
use serde_json::Value;

use crate::api::{ApprovalFact, GrantScope};
use crate::model::cards::{Choice, Row};
use crate::model::tools::{is_debug_tool, is_run_tool};
use flux_base::i18n::{tr, trf};
use flux_base::icons::IconName;

#[cfg(doc)]
use crate::api::ToolApproval;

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
#[allow(dead_code)] // B4: the card draws it.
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

/// What "Allow in This Session" covers, in a sentence.
#[allow(dead_code)] // B4: the card draws it.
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
