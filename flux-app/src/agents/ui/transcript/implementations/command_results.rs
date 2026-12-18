use std::collections::HashSet;
use std::path::Path;
use std::time::Duration;

use flux_agent::{Entry, EntryKind, Session, ToolCall, ToolEntry};

use crate::agents::ui::transcript::{BackgroundRun, thinking_label};
use crate::i18n::{tr, trf, trn};

/// The texts a command's card shows opened, as the search marks them: a long command whole, then
/// its output and its errors (part 10.2).
pub(crate) fn bash_body_texts(tool: &ToolEntry, command: &str) -> Vec<String> {
    let structured = tool
        .result
        .as_ref()
        .and_then(|result| result.structured.as_ref());
    let (stdout, stderr) = match structured {
        Some(result) if result.is_object() => (
            result["stdout"].as_str().unwrap_or("").to_string(),
            result["stderr"].as_str().unwrap_or("").to_string(),
        ),
        _ => (
            tool.result
                .as_ref()
                .map(|result| result.text.clone())
                .unwrap_or_default(),
            String::new(),
        ),
    };
    let interrupted = structured
        .and_then(|result| result["interrupted"].as_bool())
        .unwrap_or(false);
    let long_command = command.contains('\n') || command.len() > 60;
    if stdout.trim().is_empty() && stderr.trim().is_empty() && !interrupted && !long_command {
        return Vec::new();
    }
    let mut texts = Vec::new();
    if long_command {
        texts.push(command.to_string());
    }
    for output in [stdout, stderr] {
        if !output.trim().is_empty() {
            texts.push(output.trim_end().to_string());
        }
    }
    texts
}

/// The state of the background command of `tool` (a Bash call with `run_in_background`, whose
/// result came): running while the session lists its task in the background; afterwards, as the
/// task's last update says. `None` — nothing known (an old session's call).
pub(in crate::agents::ui::transcript) fn background_run(
    model: &Session,
    tool: &ToolEntry,
) -> Option<BackgroundRun> {
    let task_id = model.task_id(&tool.tool_use_id);
    if task_id.is_some_and(|id| model.background.iter().any(|task| task.task_id == id)) {
        return Some(BackgroundRun::Running);
    }
    let task = tool.task.as_ref()?;
    match task.status.as_deref()? {
        "completed" => Some(
            task.summary
                .as_deref()
                .and_then(summary_exit_code)
                .map_or(BackgroundRun::Exited(0), BackgroundRun::Exited),
        ),
        "failed" => Some(BackgroundRun::Failed),
        "killed" => Some(BackgroundRun::Stopped),
        _ => None,
    }
}

/// The exit code in a background command's summary: `Background command "…" completed (exit code
/// 1)`.
fn summary_exit_code(summary: &str) -> Option<i32> {
    let rest = &summary[summary.rfind("exit code ")? + "exit code ".len()..];
    rest.split(|c: char| !c.is_ascii_digit() && c != '-')
        .next()?
        .parse()
        .ok()
}

pub(in crate::agents::ui::transcript) fn exit_code(tool: &ToolEntry) -> Option<i32> {
    let result = tool.result.as_ref()?;
    let text = result.text.trim_start().trim_start_matches("Error: ");
    let rest = text.strip_prefix("Exit code ")?;
    rest.split(|c: char| !c.is_ascii_digit() && c != '-')
        .next()?
        .parse()
        .ok()
}

/// What a group of steps did, in short: "Thought for 6 s · read 2 files · searched 3 times".
pub(crate) fn group_summary(entries: &[&Entry]) -> String {
    let mut thought: Option<Duration> = None;
    let mut thinking = false;
    let mut streaming = false;
    let mut files: HashSet<&Path> = HashSet::new();
    let (mut searches, mut web, mut pages, mut tasks, mut tools) = (0, 0, 0, 0, 0);
    let mut commands = 0;
    let mut single_flux_tool: Option<&str> = None;
    for entry in entries {
        match &entry.kind {
            EntryKind::Thinking {
                streaming: live,
                duration,
                ..
            } => {
                thinking = true;
                streaming |= *live;
                if let Some(duration) = duration {
                    thought = Some(thought.unwrap_or_default() + *duration);
                }
            }
            EntryKind::Tool(tool) => match &tool.call {
                ToolCall::Read { path, .. } => {
                    files.insert(path.as_path());
                }
                ToolCall::Search { .. } | ToolCall::Glob { .. } => searches += 1,
                ToolCall::WebSearch { .. } => web += 1,
                ToolCall::WebFetch { .. } => pages += 1,
                ToolCall::Command { .. } => commands += 1,
                ToolCall::TaskCreate { .. }
                | ToolCall::TaskUpdate { .. }
                | ToolCall::TodoWrite { .. } => tasks += 1,
                _ => {
                    tools += 1;
                    if let Some(short) = tool
                        .name
                        .strip_prefix("mcp__flux__")
                        .or_else(|| tool.name.strip_prefix("mcp_flux_"))
                    {
                        single_flux_tool = if tools == 1 { Some(short) } else { None };
                    } else {
                        single_flux_tool = None;
                    }
                }
            },
            _ => {}
        }
    }
    let mut parts: Vec<String> = Vec::new();
    if thinking {
        parts.push(if streaming {
            tr("Thinking…").to_string()
        } else {
            thinking_label(false, 0, thought)
        });
    }
    if !files.is_empty() {
        parts.push(trn(files.len(), "read {n} file", "read {n} files"));
    }
    if searches > 0 {
        parts.push(trn(searches, "searched {n} time", "searched {n} times"));
    }
    if web > 0 {
        parts.push(trn(
            web,
            "searched the web {n} time",
            "searched the web {n} times",
        ));
    }
    if pages > 0 {
        parts.push(trn(pages, "fetched {n} page", "fetched {n} pages"));
    }
    if tasks > 0 {
        parts.push(tr("updated the tasks").to_string());
    }
    if commands > 0 {
        parts.push(trn(commands, "{n} command", "{n} commands"));
    }
    if let Some(short) = single_flux_tool {
        parts.push(trf("called flux:{0}", &[&short]));
    } else if tools > 0 {
        parts.push(trn(tools, "used {n} tool", "used {n} tools"));
    }
    capitalized(&parts.join(" · "))
}

/// The text with its first letter capitalized.
fn capitalized(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}
