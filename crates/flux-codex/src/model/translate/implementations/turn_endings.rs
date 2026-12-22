//! The end of a turn as an event, live and in the history.

use std::time::Duration;

use flux_agent::{AgentEvent, TurnSummary};
use serde_json::Value;

// --- Pure helpers ---

pub(crate) fn history_turn_end(turn: &Value) -> Option<AgentEvent> {
    let status = turn["status"].as_str()?;
    if !matches!(status, "completed" | "failed" | "interrupted") {
        return None;
    }
    let duration = turn["durationMs"]
        .as_u64()
        .map(Duration::from_millis)
        .or_else(|| {
            let started = turn["startedAt"].as_u64()?;
            let completed = turn["completedAt"].as_u64()?;
            completed.checked_sub(started).map(Duration::from_secs)
        })
        .unwrap_or_default();
    Some(turn_finished(turn, status, duration))
}

pub(in crate::model::translate) fn turn_finished(
    turn: &Value,
    status: &str,
    duration: Duration,
) -> AgentEvent {
    let errors: Vec<String> = turn
        .get("error")
        .filter(|value| !value.is_null())
        .map(|error| {
            error["message"]
                .as_str()
                .or_else(|| error.as_str())
                .unwrap_or("Turn failed")
                .to_string()
        })
        .into_iter()
        .collect();
    let reason = match status {
        "completed" => None,
        "interrupted" => Some("aborted_tools".into()),
        _ => Some(status.to_string()),
    };
    AgentEvent::TurnFinished(TurnSummary {
        duration,
        cost_usd: 0.0,
        is_error: matches!(status, "failed" | "interrupted") || !errors.is_empty(),
        reason,
        errors,
        new_lsp_errors: None,
    })
}
