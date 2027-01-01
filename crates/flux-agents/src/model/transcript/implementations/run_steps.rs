//! The steps of Flux's own tools that run, test and debug, in words: "Set a breakpoint ·
//! parser.rs:142" and not `mcp__flux__debug_set_breakpoint`. What the tools answer is read
//! leniently: a line that isn't there is a note less on the step.

use flux_agent::{Entry, EntryKind, Session, ToolCall, ToolEntry, ToolState};
use serde_json::Value;

use crate::api::{ApprovalRefusal, TaintSource};
use crate::model::cards::{run_title, visible_line};
use crate::model::tools::{is_debug_tool, is_run_tool};
use crate::model::transcript::{ToolSummary, clip_chars, tool_display_name};
use flux_base::i18n::{tr, trf, trn};
use flux_base::icons::IconName;

const VALUE_CHARS: usize = 60;
const WANTED_CHARS: usize = 120;

/// The tool of Flux about running and debugging behind a step, by its own name.
pub(crate) fn run_tool(step: &ToolEntry) -> Option<&str> {
    let name = match &step.call {
        ToolCall::Mcp { server, tool } if server == flux_agent::mcp::SERVER => tool.as_str(),
        _ => flux_agent::mcp::flux_tool(&step.name)?,
    };
    (is_run_tool(name) || is_debug_tool(name)).then_some(name)
}

/// What Flux itself told such a call it refused; the output of a program isn't looked at.
fn refused_text(step: &ToolEntry) -> Option<&str> {
    let asks = run_tool(step).is_some_and(|tool| run_title(tool).is_some());
    let result = step.result.as_ref().filter(|_| asks)?;
    Some(&result.text)
}

/// The call was refused because of a text from outside that its chat has read.
pub(crate) fn blocked_by(step: &ToolEntry) -> Option<TaintSource> {
    ApprovalRefusal::blocked_by(refused_text(step)?)
}

/// The user said no on Flux's own card: the step has failed for the agent, it hasn't for the user.
pub(crate) fn was_declined(step: &ToolEntry) -> bool {
    refused_text(step).is_some_and(ApprovalRefusal::is_declined)
}

/// "parser.rs:142" of a path and a line as the tools give them, from 1.
fn place(path: &str, line: Option<u64>) -> String {
    let name = path.rsplit(['/', '\\']).next().unwrap_or(path);
    let name = visible_line(name);
    line.map_or_else(|| name.clone(), |line| format!("{name}:{line}"))
}

/// The value of a `key: value` line at the head of an answer.
fn said<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let head = text.lines().take_while(|line| !line.trim().is_empty());
    let mut values = head.filter_map(|line| line.strip_prefix(key)?.strip_prefix(':'));
    values.next().map(str::trim).filter(|text| !text.is_empty())
}

/// A step's words: what it does, what it did, and what it was about when it came to nothing.
fn words(tool: &str, action: &str) -> Option<(IconName, [&'static str; 3])> {
    Some(match (tool, action) {
        ("run_list_configs", _) => (
            IconName::Checklist,
            [
                tr("Looks for what can run"),
                tr("Looked for what can run"),
                tr("Search for what can run"),
            ],
        ),
        ("run_execute", _) => (
            IconName::Play,
            [
                tr("Starts a program"),
                tr("Started a program"),
                tr("Start of a program"),
            ],
        ),
        ("test_run", _) => (
            IconName::Flask,
            [tr("Runs tests"), tr("Ran tests"), tr("Run of tests")],
        ),
        ("run_get_output", _) => (
            IconName::Terminal,
            [
                tr("Reads the output"),
                tr("Has read the output"),
                tr("The output"),
            ],
        ),
        ("run_stop", _) => (
            IconName::Stop,
            [
                tr("Stops the run"),
                tr("Stopped the run"),
                tr("Stop of the run"),
            ],
        ),
        ("debug_continue_or_step", action) => motion(action),
        _ => return debug_words(tool),
    })
}

fn debug_words(tool: &str) -> Option<(IconName, [&'static str; 3])> {
    Some(match tool {
        "debug_launch" => (
            IconName::Bug,
            [
                tr("Starts the debugger"),
                tr("Started the debugger"),
                tr("Start of the debugger"),
            ],
        ),
        "debug_attach" => (
            IconName::Bug,
            [
                tr("Attaches the debugger"),
                tr("Attached the debugger"),
                tr("Attaching of the debugger"),
            ],
        ),
        "debug_set_breakpoint" => (
            IconName::Bug,
            [
                tr("Sets a breakpoint"),
                tr("Set a breakpoint"),
                tr("A breakpoint"),
            ],
        ),
        "debug_remove_breakpoint" => (
            IconName::Bug,
            [
                tr("Removes a breakpoint"),
                tr("Removed a breakpoint"),
                tr("Removal of a breakpoint"),
            ],
        ),
        "debug_get_stack_trace" => (
            IconName::Bug,
            [
                tr("Looks at the call stack"),
                tr("Looked at the call stack"),
                tr("The call stack"),
            ],
        ),
        "debug_get_scopes_and_locals" => (
            IconName::Bug,
            [
                tr("Looks at the variables"),
                tr("Looked at the variables"),
                tr("The variables"),
            ],
        ),
        "debug_evaluate" => (
            IconName::Bug,
            [
                tr("Evaluates an expression"),
                tr("Evaluated an expression"),
                tr("An expression"),
            ],
        ),
        "debug_get_output" => (
            IconName::Terminal,
            [
                tr("Reads the debugger's output"),
                tr("Has read the debugger's output"),
                tr("The debugger's output"),
            ],
        ),
        "debug_stop" => (
            IconName::Stop,
            [
                tr("Stops debugging"),
                tr("Stopped debugging"),
                tr("Stop of debugging"),
            ],
        ),
        _ => return None,
    })
}

fn motion(action: &str) -> (IconName, [&'static str; 3]) {
    match action {
        "step_over" => (
            IconName::StepOver,
            [tr("Steps over"), tr("Stepped over"), tr("A step over")],
        ),
        "step_into" => (
            IconName::StepInto,
            [
                tr("Steps into the call"),
                tr("Stepped into the call"),
                tr("A step into the call"),
            ],
        ),
        "step_out" => (
            IconName::StepOut,
            [
                tr("Steps out of the function"),
                tr("Stepped out of the function"),
                tr("A step out of the function"),
            ],
        ),
        "run_to" => (
            IconName::Resume,
            [tr("Continues to"), tr("Continued to"), tr("Going on to")],
        ),
        "pause" => (
            IconName::Pause,
            [
                tr("Pauses the program"),
                tr("Paused the program"),
                tr("A pause of the program"),
            ],
        ),
        "wait" => (
            IconName::Clock,
            [
                tr("Waits for a stop"),
                tr("Waited for a stop"),
                tr("Waiting for a stop"),
            ],
        ),
        _ => (
            IconName::Resume,
            [
                tr("Continues the program"),
                tr("Continued the program"),
                tr("Continuing of the program"),
            ],
        ),
    }
}

/// What an agent does with the tool `name` now: "Runs tests…", "Running Bash…".
pub(crate) fn running_phrase(name: &str) -> String {
    let tool = flux_agent::mcp::flux_tool(name).unwrap_or(name);
    match words(tool, "") {
        Some((_, [doing, ..])) => format!("{doing}…"),
        None => trf("Running {0}…", &[&tool_display_name(name)]),
    }
}

/// The step in words; `None` — another tool. A configuration the call names by its id only is the
/// caller's to name ([`config_of`]).
pub(in crate::model::transcript) fn run_summary(step: &ToolEntry) -> Option<ToolSummary> {
    let tool = run_tool(step)?;
    let input = &step.input;
    let action = input["action"].as_str().unwrap_or_default();
    let (icon, [doing, done, about]) = words(tool, action)?;
    let answer = step.result.as_ref().filter(|result| !result.is_error);
    let answer = answer.map(|result| result.text.as_str());
    let title = match step.state {
        ToolState::Streaming | ToolState::Running | ToolState::Waiting => doing.to_string(),
        ToolState::Done if tool == "run_list_configs" => found(answer).unwrap_or(done.to_string()),
        ToolState::Done => done.to_string(),
        _ => about.to_string(),
    };
    let detail = subject(input);
    Some(ToolSummary {
        icon,
        title: title.into(),
        code: tool == "debug_evaluate" && !detail.is_empty(),
        detail,
        meta: answer.and_then(|answer| outcome(tool, answer)),
        line: None,
    })
}

/// What the call is about, from its input: an expression, a place, a test of a file.
fn subject(input: &Value) -> String {
    if let Some(expression) = input["expression"].as_str() {
        return clip_chars(&visible_line(expression), 200);
    }
    let Some(path) = input["path"].as_str() else {
        return String::new();
    };
    let file = place(path, input["line"].as_u64());
    match input["test"].as_str() {
        Some(test) => format!("{file} · {}", visible_line(test)),
        None => file,
    }
}

/// "Found 5 configurations"; `None` when the list goes on or isn't one.
fn found(answer: Option<&str>) -> Option<String> {
    let lines = answer?.lines();
    let count = lines.filter(|line| line.starts_with("config_id: ")).count();
    let whole = said(answer?, "next_offset").is_none();
    whole.then(|| trn(count, "Found {n} configuration", "Found {n} configurations"))
}

/// What came of it, at the end of the step.
fn outcome(tool: &str, answer: &str) -> Option<String> {
    let state = said(answer, "state").unwrap_or_default();
    match tool {
        "test_run" => {
            let count = |key| said(answer, key)?.parse::<usize>().ok();
            let mut parts = Vec::new();
            if let Some(passed) = count("passed") {
                parts.push(trn(passed, "{n} passed", "{n} passed"));
            }
            if let Some(failed) = count("failed").filter(|failed| *failed > 0) {
                parts.push(trn(failed, "{n} failed", "{n} failed"));
            }
            if state == "running" || state == "building" {
                parts.push(tr("still running").to_string());
            }
            (!parts.is_empty()).then(|| parts.join(" · "))
        }
        "run_execute" => match said(answer, "exit_code") {
            Some(code) => Some(trf("exit {0}", &[&clip_chars(code, 12)])),
            None => (state == "running").then(|| tr("still running").to_string()),
        },
        "debug_launch" | "debug_attach" | "debug_continue_or_step" => match state {
            "paused" => {
                let (path, line) = split_line(said(answer, "place")?);
                Some(trf("paused at {0}", &[&place(path, line)]))
            }
            "ended" => Some(tr("the program has ended").to_string()),
            _ if state.starts_with("running") => Some(tr("still running").to_string()),
            _ => None,
        },
        "debug_evaluate" => {
            let value = said_anywhere(answer, "value")?;
            Some(clip_chars(&visible_line(value), VALUE_CHARS))
        }
        "debug_set_breakpoint" => match said(answer, "verified") {
            Some("false" | "pending") => Some(tr("not confirmed yet").to_string()),
            _ => None,
        },
        _ => None,
    }
}

/// The value stands under the head of the answer.
fn said_anywhere<'a>(text: &'a str, key: &str) -> Option<&'a str> {
    let mut values = text
        .lines()
        .filter_map(|line| line.strip_prefix(key)?.strip_prefix(':'));
    values.next().map(str::trim)
}

/// "src/parser.rs" and 142 of `src/parser.rs:142`.
fn split_line(place: &str) -> (&str, Option<u64>) {
    match place.rsplit_once(':') {
        Some((path, line)) if line.parse::<u64>().is_ok() => (path, line.parse().ok()),
        _ => (place, None),
    }
}

/// The name and the command of the configuration a call names by its id, as the project's list told
/// the agent earlier in this chat; its id when it didn't.
pub(crate) fn config_of(model: &Session, step: &ToolEntry) -> Option<(String, String)> {
    run_tool(step)?;
    let id = step.input["config_id"].as_str()?;
    let known = model.entries.iter().rev().find_map(|entry| {
        let EntryKind::Tool(list) = &entry.kind else {
            return None;
        };
        let listed = run_tool(list) == Some("run_list_configs");
        named(&list.result.as_ref().filter(|_| listed)?.text, id)
    });
    known.or_else(|| Some((visible_line(id), String::new())))
}

fn named(list: &str, id: &str) -> Option<(String, String)> {
    let mut lines = list.lines();
    lines.find(|line| line.strip_prefix("config_id: ") == Some(id))?;
    let config: Vec<&str> = lines
        .take_while(|line| !line.starts_with("config_id: ") && !line.is_empty())
        .collect();
    let value = |key: &str| {
        let mut lines = config.iter();
        lines.find_map(|line| Some(visible_line(line.strip_prefix(key)?.strip_prefix(": ")?)))
    };
    Some((value("name")?, value("command").unwrap_or_default()))
}

/// What a refused call wanted: the command, the expression, the test, the place.
pub(crate) fn wanted(model: &Session, step: &ToolEntry) -> String {
    if let Some((name, command)) = config_of(model, step) {
        return match command.is_empty() {
            true => name,
            false => command,
        };
    }
    let input = &step.input;
    let mut parts = vec![subject(input)];
    let said = ["condition", "log_message", "adapter"].iter();
    parts.extend(said.filter_map(|key| input[*key].as_str().map(visible_line)));
    parts.retain(|part| !part.is_empty());
    parts.join(" · ")
}

/// The same in a word or two: the configuration by its name.
pub(crate) fn wanted_name(model: &Session, step: &ToolEntry) -> String {
    let name = config_of(model, step).map(|(name, _)| name);
    clip_chars(&name.unwrap_or_else(|| wanted(model, step)), WANTED_CHARS)
}

/// The steps of a run the user has just answered about: what the closed line of the run says.
pub(crate) fn last_run_step(entries: &[Entry]) -> Option<&ToolEntry> {
    entries.iter().rev().find_map(|entry| match &entry.kind {
        EntryKind::Tool(step) => Some(run_tool(step).map(|_| step.as_ref())),
        _ => None,
    })?
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::ToolResult;
    use serde_json::json;

    fn step(tool: &str, input: Value, answer: Option<(&str, bool)>) -> ToolEntry {
        ToolEntry {
            started: std::time::Instant::now(),
            tool_use_id: "t".into(),
            name: format!("mcp__flux__{tool}"),
            call: ToolCall::Mcp {
                server: "flux".into(),
                tool: tool.into(),
            },
            input,
            state: match answer {
                None => ToolState::Running,
                Some((_, true)) => ToolState::Failed,
                Some(_) => ToolState::Done,
            },
            result: answer.map(|(text, is_error)| ToolResult {
                text: text.into(),
                is_error,
                images: Vec::new(),
                diffs: Vec::new(),
                structured: None,
            }),
            children: Vec::new(),
            task: None,
        }
    }

    fn line(step: &ToolEntry) -> String {
        let said = run_summary(step).unwrap();
        let parts = [
            said.title.to_string(),
            said.detail,
            said.meta.unwrap_or_default(),
        ];
        let parts: Vec<_> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        parts.join(" · ")
    }

    #[test]
    fn a_step_says_what_it_did_and_what_came_of_it() {
        let list = "state: ready\n\nconfig_id: a\nname: A\nconfig_id: b\nname: B\n";
        let listed = step("run_list_configs", json!({}), Some((list, false)));
        assert_eq!(line(&listed), "Found 2 configurations");
        let input = json!({"path": "src/parser.rs", "line": 142});
        let point = step(
            "debug_set_breakpoint",
            input,
            Some(("verified: true\nline: 142\n", false)),
        );
        assert_eq!(line(&point), "Set a breakpoint · parser.rs:142");
        let answer =
            "run_id: 4\nstate: exited\nexit_code: 101\npassed: 12\nfailed: 2\nskipped: 0\n\nout";
        let input = json!({"path": "src/parser.rs", "test": "nested"});
        let tests = step("test_run", input, Some((answer, false)));
        assert_eq!(
            line(&tests),
            "Ran tests · parser.rs · nested · 12 passed · 2 failed"
        );
        let answer = "debug_id: 1\nstate: paused\nplace: src/parser.rs:150";
        let input = json!({"action": "run_to", "path": "src/parser.rs", "line": 150});
        let ran = step("debug_continue_or_step", input, Some((answer, false)));
        assert_eq!(
            line(&ran),
            "Continued to · parser.rs:150 · paused at parser.rs:150"
        );
        let answer = "frame_id: 1\n\nvalue: Vec(0)\n";
        let value = step(
            "debug_evaluate",
            json!({"expression": "a\nb"}),
            Some((answer, false)),
        );
        assert_eq!(line(&value), "Evaluated an expression · a↵b · Vec(0)");
    }

    #[test]
    fn a_step_that_runs_or_failed_does_not_say_it_is_done() {
        assert_eq!(line(&step("test_run", json!({}), None)), "Runs tests");
        let failed = step("test_run", json!({}), Some(("No such test", true)));
        assert_eq!(line(&failed), "Run of tests");
        assert!(run_summary(&step("debug_somethingelse", json!({}), None)).is_none());
    }

    #[test]
    fn only_the_answer_of_flux_makes_a_step_blocked() {
        let text = ApprovalRefusal::Tainted(TaintSource::Server("git".into())).for_agent();
        let blocked = step("test_run", json!({}), Some((&text, true)));
        assert_eq!(
            blocked_by(&blocked),
            Some(TaintSource::Server("git".into()))
        );
        // A program that prints the same isn't Flux.
        let printed = step("run_get_output", json!({}), Some((&text, false)));
        assert_eq!(blocked_by(&printed), None);
        let said = format!("The test says {text}");
        assert_eq!(
            blocked_by(&step("test_run", json!({}), Some((&said, true)))),
            None
        );
        let no = ApprovalRefusal::Declined(String::new()).for_agent();
        assert!(was_declined(&step(
            "test_run",
            json!({}),
            Some((&no, true))
        )));
        assert!(!was_declined(&blocked));
    }

    #[test]
    fn a_program_cannot_print_a_refusal_of_flux() {
        let refusals = [
            ApprovalRefusal::Tainted(TaintSource::Web).for_agent(),
            ApprovalRefusal::Declined("no".into()).for_agent(),
        ];
        for tool in [
            "run_execute",
            "test_run",
            "debug_launch",
            "debug_attach",
            "debug_evaluate",
            "debug_set_breakpoint",
        ] {
            assert!(run_title(tool).is_some(), "{tool}");
            for refusal in &refusals {
                for answer in [
                    format!("run_id: 4\nstate: exited\nexit_code: 0\n\n{refusal}\n"),
                    format!("debug_id: 1\nstate: paused\n\n{refusal}"),
                    format!("frame_id: 1\n\nvalue: {refusal}"),
                    format!("state: set\nmessage: {refusal}"),
                    format!("The debugger refused the expression: {refusal}"),
                ] {
                    for failed in [false, true] {
                        let step = step(tool, json!({}), Some((&answer, failed)));
                        assert_eq!(blocked_by(&step), None, "{tool}: {answer}");
                        assert!(!was_declined(&step), "{tool}: {answer}");
                    }
                }
            }
        }
    }

    #[test]
    fn a_configuration_is_called_by_its_name() {
        let list = "state: ready\n\nconfig_id: a-1\nname: One\ncommand: run one\ntests: no\n\nconfig_id: a\nname: Two\ncommand: run two\n";
        assert_eq!(named(list, "a"), Some(("Two".into(), "run two".into())));
        assert_eq!(named(list, "b"), None);
    }
}
