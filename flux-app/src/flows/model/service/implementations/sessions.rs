use flux_agent::{Activity, EntryKind, Notice, SessionStartOptions, Status};
use gpui::{App, AppContext as _, Entity};

use crate::agents::session::ClaudeSession;
use crate::flows::model::service::global;
use crate::i18n::tr;
use crate::workspace::Workspace;

/// Opens an agent step's conversation in an editor tab of the active Workspace window (the
/// step chat's «Open in a tab»). Call it outside the window's own event: it updates the window.
pub(crate) fn open_session_tab(session: Entity<ClaudeSession>, cx: &mut App) {
    let Some(window) = cx
        .active_window()
        .into_iter()
        .chain(cx.windows())
        .find_map(|window| window.downcast::<Workspace>())
    else {
        return;
    };
    let _ = window.update(cx, |workspace, window, cx| {
        workspace.open_flow_session_tab(session, window, cx);
    });
}

/// The conversation "Chat ↗" shows for an agent step: its session while it is live or recent,
/// otherwise one read from the agent's own history in the step's folder — read-only, and its
/// backend never starts. `None`: nothing can be shown (no folder recorded, or no such agent).
pub(crate) fn step_session(
    step: &flux_flow::AgentStepSession,
    cx: &mut App,
) -> Option<Entity<ClaudeSession>> {
    if let Some(session) =
        global(cx).and_then(|m| m.read(cx).live_session(&step.agent_id, &step.session_id))
    {
        return Some(session);
    }
    let cwd = step.cwd.clone()?;
    let factory = crate::base::agent_registry::factory(&step.agent_id, cx)?;
    let options = SessionStartOptions {
        cwd,
        session_id: Some(step.session_id.clone()),
        resume: true,
        settings: crate::base::agent_registry::agent_settings(&step.agent_id, cx),
        ..SessionStartOptions::default()
    };
    Some(cx.new(|cx| ClaudeSession::flow_history(factory, options, cx)))
}

pub(in crate::flows::model::service) fn last_turn_assistant_text(
    model: &flux_agent::Session,
) -> String {
    let start = model
        .entries
        .iter()
        .rposition(|e| matches!(e.kind, EntryKind::User(_)))
        .map_or(0, |idx| idx + 1);
    let mut parts = Vec::new();
    for entry in &model.entries[start..] {
        if let EntryKind::Text { text, .. } = &entry.kind
            && !text.trim().is_empty()
        {
            parts.push(text.trim());
        }
    }
    parts.join("\n\n")
}

/// Extracts the most specific error message from an errored turn (`TurnSummary::errors`, then any
/// error text emitted by the agent, then a fallback).
pub(in crate::flows::model::service) fn last_turn_error(
    model: &flux_agent::Session,
    assistant_text: &str,
) -> String {
    let start = model
        .entries
        .iter()
        .rposition(|e| matches!(e.kind, EntryKind::User(_)))
        .map_or(0, |idx| idx + 1);
    for entry in model.entries[start..].iter().rev() {
        if let EntryKind::TurnEnd(summary) = &entry.kind {
            let errs: Vec<&str> = summary
                .errors
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if !errs.is_empty() {
                return errs.join("\n");
            }
        }
    }
    let trimmed = assistant_text.trim();
    if !trimmed.is_empty() {
        return trimmed.to_string();
    }
    "Agent turn ended with an error.".into()
}

/// Extracts the most useful exit diagnostic from a terminated agent session (captured stderr lines
/// first, then non-zero exit code, then a generic fallback).
pub(in crate::flows::model::service) fn last_exit_error(model: &flux_agent::Session) -> String {
    for entry in model.entries.iter().rev() {
        if let EntryKind::Notice(Notice::Exited { stderr, code }) = &entry.kind {
            let lines: Vec<&str> = stderr
                .iter()
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .collect();
            if !lines.is_empty() {
                let tail = &lines[lines.len().saturating_sub(4)..];
                return tail.join("\n");
            }
            if let Some(code) = code
                && *code != 0
            {
                return format!("Agent process exited with code {code}.");
            }
            break;
        }
    }
    match &model.status {
        Status::Exited { code: Some(code) } if *code != 0 => {
            format!("Agent process exited with code {code}.")
        }
        _ => "Agent process exited before completing the turn.".into(),
    }
}

/// Counts assistant reasoning/tool rounds in the current turn (used for `max_turns` enforcement
/// and reporting accurate `turns_used`).
pub(in crate::flows::model::service) fn compute_session_activity(
    session: &ClaudeSession,
) -> (bool, String, Option<String>) {
    let session_id = session.cli_id().map(str::to_string);
    let (working, label) = match &session.model().status {
        Status::Working { activity, .. } => {
            let text = match activity {
                Activity::Requesting => tr("Starting…").to_string(),
                Activity::Thinking { .. } => tr("Thinking…").to_string(),
                Activity::Responding => tr("Writing reply…").to_string(),
                Activity::Tool(tool) => tool.clone(),
                Activity::Compacting => tr("Compacting context…").to_string(),
                Activity::Retrying { .. } => tr("Retrying…").to_string(),
            };
            (true, text)
        }
        Status::Starting => (true, tr("Starting…").to_string()),
        Status::WaitingForUser => (true, tr("Waiting approval").to_string()),
        _ => (false, tr("Completed").to_string()),
    };
    (working, label, session_id)
}

pub(in crate::flows::model::service) fn count_turn_rounds(model: &flux_agent::Session) -> u32 {
    let start = model
        .entries
        .iter()
        .rposition(|e| matches!(e.kind, EntryKind::User(_)))
        .map_or(0, |idx| idx + 1);
    let mut rounds: u32 = 0;
    let mut saw_tool_since_text = true;
    for entry in &model.entries[start..] {
        match &entry.kind {
            EntryKind::Tool(_) => {
                if !saw_tool_since_text {
                    rounds = rounds.saturating_add(1);
                } else if rounds == 0 {
                    rounds = 1;
                }
                saw_tool_since_text = true;
            }
            EntryKind::Text { text, .. } if !text.trim().is_empty() && saw_tool_since_text => {
                rounds = rounds.saturating_add(1);
                saw_tool_since_text = false;
            }
            _ => {}
        }
    }
    rounds
}
