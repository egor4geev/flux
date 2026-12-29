use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map::DefaultHasher;
use std::hash::Hash;

use flux_agent::{Entry, EntryId, EntryKind, ToolCall, ToolState};

use crate::model::transcript::{FoldKey, MessageTone, classify_user_message};
use crate::ui::transcript::{Parsed, TextJob, TranscriptState, hash_thumb_states};

/// Claude's texts, thinking, and inter-agent mailbox messages (subagents' too) that changed since
/// they were parsed, and complete ones not highlighted yet.
pub(in crate::ui::transcript) fn collect_texts(
    entries: &[Entry],
    parsed: &HashMap<EntryId, Parsed>,
    jobs: &mut Vec<TextJob>,
) {
    for entry in entries {
        let (text, streaming, breaks): (Cow<'_, str>, bool, bool) = match &entry.kind {
            EntryKind::Text { text, streaming }
            | EntryKind::Thinking {
                text, streaming, ..
            } => (Cow::Borrowed(text.as_str()), *streaming, false),
            EntryKind::User(user) => {
                let (tone, body) = classify_user_message(user);
                if tone == MessageTone::User || body.is_empty() {
                    continue;
                }
                (body, false, true)
            }
            // The plan is prose too, whole once its call is made.
            EntryKind::Tool(tool) => match &tool.call {
                ToolCall::ExitPlanMode { plan } if tool.state != ToolState::Streaming => {
                    (Cow::Borrowed(plan.as_str()), false, false)
                }
                _ => {
                    collect_texts(&tool.children, parsed, jobs);
                    continue;
                }
            },
            _ => continue,
        };
        let stale = match parsed.get(&entry.id) {
            None => true,
            Some(parsed) => {
                parsed.len != text.len()
                    || (!streaming && !parsed.highlighted && !parsed.highlighting)
            }
        };
        if stale && !text.is_empty() {
            jobs.push(TextJob {
                id: entry.id,
                text: text.into_owned(),
                streaming,
                breaks,
            });
        }
    }
}

pub(in crate::ui::transcript) fn hash_entry(
    entry: &Entry,
    state: &TranscriptState,
    hasher: &mut DefaultHasher,
) {
    entry.id.hash(hasher);
    state.toggled.contains(&entry.id).hash(hasher);
    state.shown.contains(&entry.id).hash(hasher);
    state.unclipped.contains(&entry.id).hash(hasher);
    if let EntryKind::Tool(tool) = &entry.kind {
        state
            .opened
            .contains(&FoldKey::Group(entry.id))
            .hash(hasher);
        state.opened.contains(&FoldKey::Row(entry.id)).hash(hasher);
        state.decisions.contains_key(&tool.tool_use_id).hash(hasher);
    }
    match &entry.kind {
        EntryKind::User(user) => {
            let measured = state
                .mail_measure
                .borrow()
                .get(&entry.id)
                .and_then(|measure| measure.collapsed_height)
                .map(|height| f32::from(height).to_bits());
            (
                &user.sender,
                user.text.len(),
                user.images.len(),
                user.queued,
                user.cancelled,
                user.at,
                state.mail_is_expanded(entry.id),
                measured,
            )
                .hash(hasher);
            hash_thumb_states(entry.id, user.images.len(), state, hasher);
        }
        EntryKind::Text { text, streaming } => (1u8, text.len(), streaming).hash(hasher),
        EntryKind::Thinking {
            text,
            tokens,
            streaming,
            duration,
            ..
        } => (2u8, text.len(), tokens, streaming, duration.is_some()).hash(hasher),
        EntryKind::Tool(tool) => {
            let image_count = tool.result.as_ref().map_or(0, |r| r.images.len());
            (
                3u8,
                tool.state as u8,
                tool.input.is_null(),
                tool.result.is_some(),
                image_count,
            )
                .hash(hasher);
            hash_thumb_states(entry.id, image_count, state, hasher);
            if let Some(task) = &tool.task {
                (
                    task.tokens,
                    task.tool_uses,
                    &task.last_tool,
                    &task.status,
                    task.summary.is_some(),
                )
                    .hash(hasher);
            }
            tool.children.len().hash(hasher);
            for child in &tool.children {
                hash_entry(child, state, hasher);
            }
        }
        EntryKind::Notice(notice) => (4u8, std::mem::discriminant(notice)).hash(hasher),
        EntryKind::TurnEnd(summary) => (5u8, summary.is_error).hash(hasher),
        EntryKind::Shell(shell) => (
            6u8,
            shell.output.len(),
            shell.state as u8,
            shell.exit_code,
            shell.delivered,
        )
            .hash(hasher),
    }
}
