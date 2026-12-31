//! `agent-run:`, `agent-ask:`, `agent-start:`, `agent-debug:` and `agent-eval:`: what an agent runs, asks about and
//! debugs in the window, without an agent.

use std::time::Duration;

use gpui::{AnyWindowHandle, AsyncApp, Context, Window};

use crate::agents::api::{
    ApprovalFact, ApprovalGrant, GrantScope, LiveRun, LiveRunId, LiveRunState, ToolApproval,
};
use crate::app::services::scenario::STEP_PAUSE;
use crate::workspace::Workspace;

/// A step about an agent; `None` — the step is another one.
pub(in crate::app::services::scenario) fn agent_step(
    step: &str,
    window: AnyWindowHandle,
    cx: &mut AsyncApp,
) -> Option<Duration> {
    let (kind, what) = step.split_once(':')?;
    if !matches!(
        kind,
        "agent-run" | "agent-ask" | "agent-start" | "agent-debug" | "agent-eval"
    ) {
        return None;
    }
    // `2/tests`: the second session; without a number the first one.
    let (number, what) = match what.split_once('/') {
        Some((number, rest)) if number.parse::<usize>().is_ok() => (number.parse().ok()?, rest),
        _ => (1, what),
    };
    let done = window.downcast::<Workspace>().and_then(|window| {
        let act = |workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>| {
            act(workspace, kind, number, what, window, cx)
        };
        window.update(cx, act).ok()?
    });
    let result = if done.is_some() { "done" } else { "BAD STEP" };
    println!("{} -> {result}", step.to_uppercase());
    Some(STEP_PAUSE)
}

fn act(
    workspace: &mut Workspace,
    kind: &str,
    number: usize,
    what: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Option<()> {
    let session = workspace.scenario_session(number, cx)?;
    let id = session.entity_id();
    match kind {
        "agent-run" => {
            let runs = what.split(',').filter(|run| *run != "none").enumerate();
            let runs = runs.map(|(index, run)| live_run((number * 100 + index) as u64, run));
            let runs = runs.collect::<Option<Vec<_>>>()?;
            workspace.scenario_live_runs(id, runs, cx);
        }
        "agent-ask" => {
            let request = format!("scenario-{number}-{}", what.replace(',', "-"));
            workspace.scenario_ask(&session, request, approval(what)?, cx);
        }
        "agent-eval" => workspace.scenario_evaluate(what, cx),
        _ => {
            let name = what.replace('_', " ");
            workspace.scenario_start(id, &name, kind == "agent-debug", window, cx)?;
        }
    }
    Some(())
}

/// `tests`, `debug@very_long_name.rs:1402`, `program@server`: a kind and, after `@`, the place it
/// stands at or its title.
fn live_run(number: u64, text: &str) -> Option<LiveRun> {
    let (kind, name) = text.split_once('@').unwrap_or((text, ""));
    let name = name.replace('_', " ");
    let named = |other: &str| match name.is_empty() {
        true => other.to_string(),
        false => name.clone(),
    };
    let debugging = |place: Option<String>, taken| LiveRunState::Debugging { place, taken };
    let testing = |done, of, failed| LiveRunState::Testing { done, of, failed };
    let (title, state) = match kind {
        "debug" => (
            "cargo test".into(),
            debugging(Some(named("parser.rs:142")), false),
        ),
        "debug-running" => ("cargo test".into(), debugging(None, false)),
        "debug-building" => ("cargo test".into(), LiveRunState::Preparing),
        "debug-taken" => (
            "cargo test".into(),
            debugging(Some(named("parser.rs:142")), true),
        ),
        "tests" => (named("cargo test"), testing(9, Some(14), 0)),
        "tests-failed" => (named("cargo test"), testing(9, Some(14), 2)),
        "tests-unknown" => (named("cargo test"), testing(9, None, 0)),
        "tests-first" => (named("cargo test"), testing(0, None, 0)),
        "program" => (named("server"), LiveRunState::Running),
        "program-building" => (named("server"), LiveRunState::Preparing),
        _ => return None,
    };
    let id = match kind.starts_with("debug") {
        true => LiveRunId::Debug(number),
        false => LiveRunId::Run(number),
    };
    Some(LiveRun { id, title, state })
}

/// `launch,stops,long`: one of the six cards and what is special about it.
fn approval(text: &str) -> Option<ToolApproval> {
    let mut words = text.split(',');
    let mut card = known_card(words.next()?)?;
    for word in words {
        match word {
            "once" => card.grant = None,
            "stops" => card
                .facts
                .push((ApprovalFact::Stops, "Сервер разработки".into())),
            "long" => {
                let more =
                    (1..=40).map(|n| format!(" \\\n  --shard {n}/40 --output 'отчёт {n}.json'"));
                card.code.extend(more);
            }
            // One line that wraps to several.
            "wide" => card
                .code
                .push_str(&" --feature 'имя с пробелом'".repeat(10)),
            // What runs before it is long too.
            "before" => {
                let more = " && npm run check-everything-first".repeat(12);
                card.facts.push((ApprovalFact::Before, more));
            }
            "vars" => {
                let names = (1..=20).map(|n| format!("ORBIT_SETTING_{n}"));
                let names = names.collect::<Vec<_>>().join(", ");
                card.facts.push((ApprovalFact::Variables, names));
            }
            // What tries to pass for something else.
            "unseen" => card
                .code
                .push_str(" # \u{202e}gnp.txt\u{202c}\u{1b}[8m\u{200b}\r"),
            _ => return None,
        }
    }
    Some(card)
}

fn known_card(kind: &str) -> Option<ToolApproval> {
    use ApprovalFact::*;
    let card = |tool: &str, subject: &str, code: &str, facts: &[(ApprovalFact, &str)], scope| {
        let facts = facts.iter().map(|(fact, text)| (*fact, text.to_string()));
        ToolApproval {
            tool: tool.into(),
            subject: subject.into(),
            code: code.into(),
            facts: facts.collect(),
            grant: Some(ApprovalGrant {
                key: format!("{tool} {code}"),
                scope,
            }),
        }
    };
    Some(match kind {
        "run" => card(
            "run_execute",
            "server",
            "node web/server.js --port 5173",
            &[
                (Folder, "web"),
                (Before, "npm run build"),
                (Variables, "PORT, NODE_ENV"),
            ],
            GrantScope::Command,
        ),
        "tests" => card(
            "test_run",
            "cargo test",
            "cargo test --package orbit -- parser::nested",
            &[
                (Tests, "parser::nested, parser::empty"),
                (Variables, "RUST_LOG"),
            ],
            GrantScope::Runner("cargo test".into()),
        ),
        "launch" => card(
            "debug_launch",
            "Тесты парсера",
            "cargo test --package orbit -- parser::nested --exact",
            &[
                (Adapter, "CodeLLDB"),
                (Folder, "crates/orbit"),
                (Variables, "RUST_LOG, ORBIT_HOME"),
            ],
            GrantScope::Command,
        ),
        "attach" => card(
            "debug_attach",
            "server",
            "node web/server.js (PID 4120)",
            &[(Adapter, "JavaScript"), (Folder, "web")],
            GrantScope::Command,
        ),
        "evaluate" => card(
            "debug_evaluate",
            "tokens.iter().filter(|t| t.is_open()).count()",
            "tokens.iter()\n    .filter(|t| t.is_open()) // открывающие скобки\n    .count()",
            &[(Frame, "parser::parse_nested · parser.rs:142")],
            GrantScope::Debugging,
        ),
        "breakpoint" => card(
            "debug_set_breakpoint",
            "parser.rs:142",
            "depth > 3 && tokens.len() == 0",
            &[(Line, "src/parser.rs:142")],
            GrantScope::Debugging,
        ),
        _ => return None,
    })
}
