//! Trigger events, run identifiers, live trace events, dry-run reports, and sanitized log entries.

use std::collections::HashMap;

use flux_agent::AgentId;

pub use crate::api::{
    AgentStepSession, ApprovalResolution, ApprovalSummary, DigestReason, DryRunOptions,
    DryRunReport, EventScope, EventSource, FlowNotification, IngestOutcome, MediaAttachment,
    NotificationKind, PauseReason, RunId, RunIoSnapshot, RunLogEntry, RunStatus, StepIoRecord,
    TraceEvent, TriggerEvent,
};

/// Maximum length of a sanitized summary written to `flow-runs.jsonl` (ADR-045).
pub const MAX_LOG_SUMMARY_CHARS: usize = 200;

/// One entry per run, newest last: a run is logged once per state it ended in (paused, then
/// completed), and the journal shows its latest state at the place of its last record. Agent
/// steps of earlier records the latest one lacks are kept in front of its own.
pub fn latest_run_entries(entries: Vec<RunLogEntry>) -> Vec<RunLogEntry> {
    let mut slots: Vec<Option<RunLogEntry>> = Vec::with_capacity(entries.len());
    let mut index: HashMap<RunId, usize> = HashMap::new();
    for mut entry in entries {
        if let Some(prev_slot) = index.get(&entry.run_id).copied()
            && let Some(prev) = slots[prev_slot].take()
        {
            let mut steps: Vec<AgentStepSession> = prev
                .agent_steps
                .into_iter()
                .filter(|s| !entry.agent_steps.iter().any(|n| n.node_id == s.node_id))
                .collect();
            steps.append(&mut entry.agent_steps);
            entry.agent_steps = steps;
            if entry.session_id.is_none() {
                entry.agent_id = entry.agent_id.or(prev.agent_id);
                entry.session_id = prev.session_id;
            }
        }
        index.insert(entry.run_id.clone(), slots.len());
        slots.push(Some(entry));
    }
    slots.into_iter().flatten().collect()
}

/// Helper to build a safe, bounded log summary that never includes raw message text.
pub fn safe_summary(text: &str) -> String {
    let single_line: String = text
        .chars()
        .map(|c| {
            if matches!(c, '\n' | '\r' | '\t') {
                ' '
            } else {
                c
            }
        })
        .collect();
    crate::template::truncate_chars(single_line.trim(), MAX_LOG_SUMMARY_CHARS)
}

/// Utility for attaching an optional [`AgentId`] into a serializable field.
pub fn agent_id_string(agent: Option<&AgentId>) -> Option<String> {
    agent.map(|id| id.as_str().to_string())
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use super::*;
    use crate::model::{FlowId, NodeId};

    fn entry(run: &str, status: RunStatus, steps: &[(&str, &str)]) -> RunLogEntry {
        RunLogEntry {
            private: false,
            run_id: RunId::new(run),
            flow_id: FlowId::from("f"),
            event_id: format!("ev-{run}"),
            started_at_unix: 1,
            finished_at_unix: 2,
            status,
            path: steps.iter().map(|(n, _)| NodeId::new(*n)).collect(),
            edges: Vec::new(),
            step_durations_ms: Vec::new(),
            summary: String::new(),
            agent_id: steps.last().map(|_| "claude".to_string()),
            session_id: steps.last().map(|(_, s)| s.to_string()),
            agent_steps: steps
                .iter()
                .map(|(n, s)| AgentStepSession {
                    node_id: NodeId::new(*n),
                    agent_id: "claude".into(),
                    session_id: s.to_string(),
                    cwd: Some(PathBuf::from("/work")),
                })
                .collect(),
        }
    }

    #[test]
    fn latest_run_entries_keeps_one_row_per_run_at_its_last_record() {
        let runs = latest_run_entries(vec![
            entry("run-1", RunStatus::Paused, &[("a", "s1")]),
            entry("run-2", RunStatus::Completed, &[]),
            entry("run-1", RunStatus::Completed, &[("b", "s2")]),
        ]);
        let ids: Vec<(&str, RunStatus)> = runs
            .iter()
            .map(|r| (r.run_id.as_str(), r.status.clone()))
            .collect();
        assert_eq!(
            ids,
            vec![
                ("run-2", RunStatus::Completed),
                ("run-1", RunStatus::Completed)
            ]
        );
        // The paused record's step is kept in front of the completed record's own.
        let steps: Vec<&str> = runs[1]
            .agent_steps
            .iter()
            .map(|s| s.session_id.as_str())
            .collect();
        assert_eq!(steps, vec!["s1", "s2"]);
    }

    #[test]
    fn old_entries_without_agent_steps_load_and_map_to_the_last_agent_node() {
        let old = r#"{"run_id":"run-9","flow_id":"f","event_id":"e","started_at_unix":1,
            "finished_at_unix":2,"status":"completed","path":["t","ag","send"],"edges":[],
            "step_durations_ms":[],"summary":"","agent_id":"claude","session_id":"s9"}"#;
        let entry: RunLogEntry = serde_json::from_str(old).unwrap();
        assert!(entry.agent_steps.is_empty());
        let steps = entry.agent_steps_or_legacy(|id| id.as_str() == "ag");
        assert_eq!(steps.len(), 1);
        assert_eq!(steps[0].node_id.as_str(), "ag");
        assert_eq!(steps[0].session_id, "s9");
        assert_eq!(steps[0].cwd, None);
        // A new entry without steps writes no empty field.
        let mut fresh = entry.clone();
        fresh.session_id = None;
        assert!(
            !serde_json::to_string(&fresh)
                .unwrap()
                .contains("agent_steps")
        );
    }
}
