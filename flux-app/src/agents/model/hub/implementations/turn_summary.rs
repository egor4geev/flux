use flux_agent::{EntryId, EntryKind, Notice, Session, Status};
use flux_plugin::claude_remote::{TurnFile, TurnSummary};

use crate::agents::model::hub::{relative, remote_context};

/// The last turn's end (a `TurnEnd` entry), or the `turn`th one (from 1).
pub(in crate::agents::model::hub) fn turn_end(
    model: &Session,
    turn: Option<u32>,
) -> Result<EntryId, String> {
    let ends: Vec<EntryId> = model
        .entries
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
        .map(|entry| entry.id)
        .collect();
    match turn {
        None => ends.last(),
        Some(turn) => (turn as usize)
            .checked_sub(1)
            .and_then(|index| ends.get(index)),
    }
    .copied()
    .ok_or_else(|| "No such turn".to_string())
}

/// What the turn that just ended did.
pub(in crate::agents::model::hub) fn turn_summary(
    model: &Session,
    is_error: bool,
) -> Option<TurnSummary> {
    let entries = &model.entries;
    let end = entries
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))?;
    let EntryKind::TurnEnd(summary) = &entries[end].kind else {
        return None;
    };
    let start = entries[..end]
        .iter()
        .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
        .map_or(0, |index| index + 1);
    let turn = entries
        .iter()
        .filter(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
        .count() as u32;
    let cwd = &model.info.cwd;
    let text = entries[start..end]
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Text { text, .. } => Some(text.clone()),
            _ => None,
        })
        .unwrap_or_default();
    Some(TurnSummary {
        turn,
        files: model
            .turn_changes(entries[end].id)
            .into_iter()
            .map(|file| TurnFile {
                path: relative(&file.path, cwd),
                added: file.added as u32,
                removed: file.removed as u32,
                created: file.created,
            })
            .collect(),
        failed: is_error || summary.is_error,
        text,
        seconds: summary.duration.as_secs() as u32,
        context: model.context.map(remote_context),
    })
}

/// Why the process stopped, when it failed: its last lines, as the chat's error card shows them.
pub(in crate::agents::model::hub) fn exit_error(
    model: &Session,
    agent_name: &str,
) -> Option<String> {
    let Status::Exited { code } = model.status else {
        return None;
    };
    if code == Some(0) {
        return None;
    }
    let stderr = model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Notice(Notice::Exited { stderr, .. }) => Some(stderr.join("\n")),
            _ => None,
        })
        .filter(|stderr| !stderr.trim().is_empty());
    Some(stderr.unwrap_or_else(|| match code {
        Some(code) => format!("{agent_name} stopped (exit code {code})"),
        None => format!("{agent_name} stopped"),
    }))
}

/// Claude's newest message: its entry, text, and whether it is still being written.
pub(in crate::agents::model::hub) fn last_text(model: &Session) -> Option<(EntryId, &str, bool)> {
    model
        .entries
        .iter()
        .rev()
        .find_map(|entry| match &entry.kind {
            EntryKind::Text { text, streaming } => Some((entry.id, text.as_str(), *streaming)),
            _ => None,
        })
}

pub(in crate::agents::model::hub) fn text_of(model: &Session, message: EntryId) -> Option<&str> {
    model.entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::Text { text, .. } if entry.id == message => Some(text.as_str()),
        _ => None,
    })
}
