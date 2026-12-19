use std::time::Duration;

use flux_agent::session::TaskProgress;
use flux_agent::{EntryKind, ToolEntry, ToolState};
use serde_json::Value;

use crate::agents::model::transcript::{
    clip_chars, first_lines, format_duration, format_tokens, plain_text, tool_display_name,
};
use crate::i18n::{trf, trn};

/// A subagent still works: its call runs, or it went to the background and its task isn't over.
pub(in crate::agents) fn agent_running(tool: &ToolEntry) -> bool {
    matches!(tool.state, ToolState::Streaming | ToolState::Running)
        || tool.task.as_ref().is_some_and(|task| {
            task.background
                && !matches!(
                    task.status.as_deref(),
                    Some("completed" | "failed" | "killed" | "stopped")
                )
        })
}

/// A running subagent's progress: its last tool, tool calls, tokens.
pub(in crate::agents) fn agent_progress(tool: &ToolEntry) -> Option<String> {
    let task: &TaskProgress = tool.task.as_ref()?;
    let mut parts = Vec::new();
    if let Some(last) = &task.last_tool {
        parts.push(tool_display_name(last));
    }
    if let Some(uses) = task.tool_uses {
        parts.push(trn(uses as usize, "{n} tool use", "{n} tool uses"));
    }
    if let Some(tokens) = task.tokens {
        parts.push(trf("{0} tokens", &[&format_tokens(tokens)]));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// A finished subagent's totals: tool calls and how long it took.
pub(in crate::agents) fn agent_totals(result: &Value) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(uses) = result["totalToolUseCount"].as_u64() {
        parts.push(trn(uses as usize, "{n} tool use", "{n} tool uses"));
    }
    if let Some(ms) = result["totalDurationMs"].as_u64() {
        parts.push(format_duration(Duration::from_millis(ms)));
    }
    (!parts.is_empty()).then(|| parts.join(" · "))
}

/// A subagent's answer: its last text, else the summary of its task, else the call's result.
pub(in crate::agents) fn agent_answer(tool: &ToolEntry) -> Option<String> {
    let last_text = tool
        .children
        .iter()
        .rev()
        .find_map(|child| match &child.kind {
            EntryKind::Text { text, .. } if !text.trim().is_empty() => Some(text.clone()),
            _ => None,
        });
    last_text
        .or_else(|| tool.task.as_ref().and_then(|task| task.summary.clone()))
        .or_else(|| {
            tool.result
                .as_ref()
                .and_then(|result| result.structured.as_ref())
                .and_then(|result| result["content"].as_array())
                .map(|parts| {
                    parts
                        .iter()
                        .filter_map(|part| part["text"].as_str())
                        .collect::<Vec<_>>()
                        .join("\n")
                })
        })
        .filter(|text| !text.trim().is_empty())
}

/// A subagent still works (the subagent's view, part 10.2).
pub(crate) fn agent_is_running(tool: &ToolEntry) -> bool {
    agent_running(tool)
}

/// A subagent's totals for its view's bar: how far it got while it works, what it took when done.
pub(crate) fn agent_totals_label(tool: &ToolEntry) -> Option<String> {
    if agent_running(tool) {
        return agent_progress(tool);
    }
    tool.result
        .as_ref()
        .and_then(|result| result.structured.as_ref())
        .filter(|result| result["status"] == "completed")
        .and_then(agent_totals)
}

/// The answer a finished subagent's card shows: its first lines, plain, clipped.
pub(crate) fn agent_card_answer(tool: &ToolEntry) -> Option<String> {
    (!agent_running(tool))
        .then(|| agent_answer(tool))
        .flatten()
        .map(|answer| clip_chars(&plain_text(&first_lines(&answer, 2)), 280))
}

#[test]
fn totals_skip_missing_counters() {
    assert_eq!(agent_totals(&serde_json::json!({})), None);
    assert_eq!(
        agent_totals(&serde_json::json!({"totalDurationMs": 3000})),
        Some(format_duration(Duration::from_secs(3)))
    );
}
