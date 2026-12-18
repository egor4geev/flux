use std::path::Path;

use flux_agent::{EntryId, EntryKind, ImageAttachment, Session, ToolEntry};
use flux_plugin::claude_remote::{RemoteSteps, TranscriptItem};

use crate::agents::session::ClaudeSession;
use crate::agents::transcript::Item;

/// A picture larger than this isn't sent (as the chat's field: the CLI scales the rest).
const MAX_IMAGE_BYTES: usize = 10 * 1024 * 1024;

/// A group of steps as the chat groups them — the one the conversation ends with, or the one that
/// starts at the entry `at` — with the entry it starts at (a group needs a tool among its steps:
/// thinking alone is the session's activity).
pub(in crate::agents::services::hub) fn group_steps(
    model: &Session,
    session: &ClaudeSession,
    at: Option<EntryId>,
) -> Option<(EntryId, RemoteSteps)> {
    let entries = &model.entries;
    let tools = session.plugin_tools();
    let owner = |entry: &flux_agent::Entry| match &entry.kind {
        EntryKind::Tool(tool) => tools.of_step(&tool.name).map(|tool| tool.plugin.clone()),
        _ => None,
    };
    let items = crate::agents::transcript::items(entries, &owner);
    let span = |item: &Item| match item {
        Item::Group { start, end } => Some((*start, *end)),
        Item::Entry(index) if crate::agents::transcript::is_minor(&entries[*index].kind) => {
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
            EntryKind::Tool(tool) => Some(step_line(tool, &model.info.cwd, &model.tasks)),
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
            summary: crate::agents::transcript::group_summary(&group),
            lines,
            done: false,
        },
    ))
}

/// A step as the chat's row says it: «Read src/config.rs».
fn step_line(tool: &ToolEntry, root: &Path, tasks: &[flux_agent::TaskItem]) -> String {
    let summary = crate::agents::transcript::tool_summary(tool, root, tasks);
    let mut line = summary.title.to_string();
    if !summary.detail.is_empty() {
        line.push(' ');
        line.push_str(&summary.detail);
    }
    if let Some(meta) = summary.meta {
        line.push_str(" — ");
        line.push_str(&meta);
    }
    line
}

/// The last `count` messages of the conversation, the user's and Claude's, as Markdown.
pub(in crate::agents::services::hub) fn transcript_items(
    entries: &[flux_agent::Entry],
    count: usize,
) -> Vec<TranscriptItem> {
    let mut items: Vec<TranscriptItem> = entries
        .iter()
        .filter_map(|entry| match &entry.kind {
            EntryKind::User(user) if !user.cancelled => Some(TranscriptItem {
                user: true,
                text: crate::agents::transcript::bubble_text(&user.text).to_string(),
            }),
            EntryKind::Text { text, .. } if !text.trim().is_empty() => Some(TranscriptItem {
                user: false,
                text: text.clone(),
            }),
            _ => None,
        })
        .collect();
    let skip = items.len().saturating_sub(count);
    items.drain(..skip);
    items
}

/// A picture a plugin sends: the formats the chat's field takes.
pub(in crate::agents::services::hub) fn read_image(path: &Path) -> Result<ImageAttachment, String> {
    let extension = path
        .extension()
        .and_then(|extension| extension.to_str())
        .map(str::to_ascii_lowercase)
        .unwrap_or_default();
    let media_type = match extension.as_str() {
        "png" => "image/png",
        "jpg" | "jpeg" => "image/jpeg",
        "gif" => "image/gif",
        "webp" => "image/webp",
        _ => return Err("Only PNG, JPEG, GIF and WebP pictures can be sent".into()),
    };
    let data = std::fs::read(path).map_err(|err| format!("{}: {err}", path.display()))?;
    if data.len() > MAX_IMAGE_BYTES {
        return Err("The picture is larger than 10 MB".into());
    }
    Ok(ImageAttachment {
        media_type: media_type.to_string(),
        data: data.into(),
    })
}
