use flux_agent::{EntryId, EntryKind, Session, ToolEntry};
use flux_plugin::claude_remote::{RemoteSteps, TranscriptItem};

use crate::session::AgentSession;
use crate::transcript::Item;

/// A group of steps as the chat groups them — the one the conversation ends with, or the one that
/// starts at the entry `at` — with the entry it starts at (a group needs a tool among its steps:
/// thinking alone is the session's activity).
pub(in crate::model::hub) fn group_steps(
    model: &Session,
    session: &AgentSession,
    at: Option<EntryId>,
) -> Option<(EntryId, RemoteSteps)> {
    let entries = &model.entries;
    let tools = session.plugin_tools();
    let owner = |entry: &flux_agent::Entry| match &entry.kind {
        EntryKind::Tool(tool) => tools.of_step(&tool.name).map(|tool| tool.plugin.clone()),
        _ => None,
    };
    let items = crate::transcript::items(entries, &owner);
    let span = |item: &Item| match item {
        Item::Group { start, end } => Some((*start, *end)),
        Item::Entry(index) if crate::transcript::is_minor(&entries[*index].kind) => {
            Some((*index, *index + 1))
        }
        Item::Entry(_) => None,
    };
    let (start, end) = match at {
        None => span(items.last()?)?,
        Some(at) => items
            .iter()
            .filter_map(span)
            .find(|(start, _)| entries[*start].id == at)?,
    };
    let group: Vec<&flux_agent::Entry> = entries[start..end].iter().collect();
    let lines: Vec<String> = group
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::Tool(tool) => Some(step_line(tool, model)),
            _ => None,
        })
        .collect();
    if lines.is_empty() {
        return None;
    }
    Some((
        entries[start].id,
        RemoteSteps {
            group: 0,
            summary: crate::transcript::group_summary(&group),
            lines,
            done: false,
        },
    ))
}

/// A step as the chat's row says it: «Read src/config.rs».
fn step_line(tool: &ToolEntry, model: &Session) -> String {
    let summary = crate::transcript::tool_summary(tool, &model.info.cwd, &model.tasks);
    let config = crate::model::transcript::config_of(model, tool).map(|(name, _)| name);
    let detail = config.unwrap_or(summary.detail);
    let mut line = summary.title.to_string();
    if !detail.is_empty() {
        line.push(' ');
        line.push_str(&detail);
    }
    if let Some(meta) = summary.meta {
        line.push_str(" — ");
        line.push_str(&meta);
    }
    line
}

/// The last `count` messages of the conversation, the user's and Claude's, as Markdown.
pub(crate) fn transcript_items(entries: &[flux_agent::Entry], count: usize) -> Vec<TranscriptItem> {
    let mut items: Vec<TranscriptItem> = entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::User(user) if !user.cancelled => Some(TranscriptItem {
                user: true,
                text: crate::transcript::bubble_text(&user.text).to_string(),
            }),
            EntryKind::Text { text, .. } if !text.trim().is_empty() => Some(TranscriptItem {
                user: false,
                text: flux_base::markdown::strip_flux_markup(text),
            }),
            _ => None,
        })
        .collect();
    let skip = items.len().saturating_sub(count);
    items.drain(..skip);
    items
}
