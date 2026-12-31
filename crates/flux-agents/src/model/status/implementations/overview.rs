use std::time::Duration;

use flux_agent::{Entry, EntryId, EntryKind, PendingKind, Session, Status, ToolCall, ToolState};

#[cfg(test)]
use crate::model::status::phrase;
use crate::model::status::{Glance, GlanceState, Running, turn_failed};
use crate::transcript::first_line;
use flux_base::i18n::{tr, trf};

/// A command's line in the tooltip, at most.
const COMMAND_MAX_CHARS: usize = 60;

/// The session's status from its model.
pub fn glance(model: &Session) -> Glance {
    let state = match &model.status {
        // The agent is alive, its last answer is an error: that is what there is to know.
        Status::Idle if turn_failed(&model.entries) => GlanceState::Failed,
        Status::Draft | Status::Idle => GlanceState::Idle,
        Status::Starting => GlanceState::Starting,
        Status::Working { .. } if !model.pending.is_empty() => GlanceState::Waiting,
        Status::Working { .. } => GlanceState::Working,
        Status::WaitingForUser => GlanceState::Waiting,
        Status::Exited { code } if *code != Some(0) && code.is_some() => GlanceState::Failed,
        Status::Exited { .. } => GlanceState::Stopped,
    };
    let since = match &model.status {
        Status::Working { since, .. } => Some(*since),
        _ => None,
    };
    let running = |entry: &&Entry| matches!(&entry.kind, EntryKind::Tool(tool) if tool.state == ToolState::Running);
    let command = model
        .entries
        .iter()
        .rev()
        .filter(running)
        .find_map(|entry| match &entry.kind {
            EntryKind::Tool(tool) => match &tool.call {
                ToolCall::Command { command, .. } => Some(Running {
                    entry: entry.id,
                    label: clip(&first_line(command), COMMAND_MAX_CHARS),
                    detail: None,
                }),
                _ => None,
            },
            _ => None,
        });
    let agents: Vec<Running> = model
        .entries
        .iter()
        .filter(running)
        .filter_map(|entry| match &entry.kind {
            EntryKind::Tool(tool) => match &tool.call {
                ToolCall::Subagent { description, .. } => Some(Running {
                    entry: entry.id,
                    label: description.clone(),
                    detail: tool
                        .task
                        .as_ref()
                        .and_then(|task| task.last_tool.clone())
                        .or_else(|| last_tool(&tool.children)),
                }),
                _ => None,
            },
            _ => None,
        })
        .collect();
    let pending = model.pending.first();
    let waiting = pending.map(|pending| match &pending.kind {
        PendingKind::Questions(questions) => questions
            .first()
            .map(|question| question.question.clone())
            .unwrap_or_else(|| pending.display_name.clone()),
        PendingKind::Plan { .. } => tr("Claude's plan is ready").to_string(),
        _ => match &pending.description {
            Some(about) if *about != pending.display_name => {
                format!("{}: {about}", pending.display_name)
            }
            _ => pending.display_name.clone(),
        },
    });
    let target = pending
        .and_then(|pending| find_call(&model.entries, &pending.tool_use_id))
        .or(command.as_ref().map(|command| command.entry))
        .or(agents.first().map(|agent| agent.entry));
    Glance {
        state,
        since,
        command,
        agents,
        background: model.background.len(),
        waiting,
        target,
    }
}

/// The entry of a tool call, by the CLI's id, at any depth (a subagent's question).
fn find_call(entries: &[Entry], tool_use_id: &str) -> Option<EntryId> {
    entries.iter().find_map(|entry| match &entry.kind {
        EntryKind::Tool(tool) if tool.tool_use_id == tool_use_id => Some(entry.id),
        EntryKind::Tool(tool) => find_call(&tool.children, tool_use_id),
        _ => None,
    })
}

/// A subagent's newest tool call, when its progress didn't name one.
fn last_tool(children: &[Entry]) -> Option<String> {
    children.iter().rev().find_map(|entry| match &entry.kind {
        EntryKind::Tool(tool) => Some(tool.name.clone()),
        _ => None,
    })
}

pub(in crate::model::status) fn clip(text: &str, max: usize) -> String {
    if text.chars().count() <= max {
        return text.to_string();
    }
    let mut clipped: String = text.chars().take(max.saturating_sub(1)).collect();
    clipped.push('…');
    clipped
}

/// "12 s", "3 min", "2 h": a badge's clock.
pub(crate) fn compact_elapsed(elapsed: Duration) -> String {
    let seconds = elapsed.as_secs();
    match seconds {
        0..60 => trf("{0} s", &[&seconds]),
        60..3600 => trf("{0} min", &[&(seconds / 60)]),
        _ => trf("{0} h", &[&(seconds / 3600)]),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::status::{Tone, activity, host};
    use flux_agent::{Activity, AgentId, ToolEntry};
    use serde_json::json;
    use std::path::PathBuf;
    use std::time::Instant;

    fn test_session() -> Session {
        Session::new(AgentId::from("claude"), PathBuf::from("/project"))
    }

    fn tool(id: EntryId, name: &str, call: ToolCall, state: ToolState) -> Entry {
        Entry {
            id,
            kind: EntryKind::Tool(Box::new(ToolEntry {
                started: Instant::now(),
                tool_use_id: format!("toolu_{id}"),
                name: name.to_string(),
                call,
                input: json!({}),
                state,
                result: None,
                children: Vec::new(),
                task: None,
            })),
        }
    }

    /// The hub tells plugins what a waiting session asks in the words of its own agent: a Gemini
    /// session read "Claude wants to run a command" before.
    #[test]
    fn a_waiting_session_names_its_own_agent() {
        let mut model = Session::new(AgentId::from("gemini"), PathBuf::from("/project"));
        model.status = Status::WaitingForUser;
        model.pending.push(flux_agent::Pending {
            id: "acp-1-2".into(),
            tool_use_id: "call_1".into(),
            tool: "run_command".into(),
            display_name: "run_command".into(),
            description: None,
            input: json!({ "command": "echo hi" }),
            kind: PendingKind::Tool,
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: true,
        });
        assert_eq!(activity(&model, "Gemini"), "Gemini wants to run a command");
        // Flux's own question may be named as what it is about: once is enough.
        let mut waiting = |about: &str| {
            model.pending[0].display_name = "server".into();
            model.pending[0].description = Some(about.into());
            glance(&model).waiting
        };
        assert_eq!(waiting("server").as_deref(), Some("server"));
        assert_eq!(waiting("starts").as_deref(), Some("server: starts"));
    }

    #[test]
    fn a_running_command_and_subagents_show() {
        let mut model = test_session();
        model.status = Status::Working {
            since: Instant::now(),
            activity: Activity::Tool("Bash".into()),
        };
        model.entries = vec![
            tool(
                1,
                "Read",
                ToolCall::Read {
                    path: PathBuf::from("/project/a.rs"),
                    offset: None,
                    limit: None,
                },
                ToolState::Done,
            ),
            tool(
                2,
                "Bash",
                ToolCall::Command {
                    command: "cargo test\n--quiet".into(),
                    description: None,
                    background: false,
                },
                ToolState::Running,
            ),
            tool(
                3,
                "Agent",
                ToolCall::Subagent {
                    description: "Find calls".into(),
                    subagent_type: None,
                    prompt: "…".into(),
                    background: false,
                },
                ToolState::Running,
            ),
            tool(
                4,
                "Agent",
                ToolCall::Subagent {
                    description: "Old".into(),
                    subagent_type: None,
                    prompt: "…".into(),
                    background: false,
                },
                ToolState::Done,
            ),
        ];
        let glance = glance(&model);
        assert_eq!(glance.state, GlanceState::Working);
        // A command of several lines: its first one, marked as cut.
        assert_eq!(
            glance.command.as_ref().map(|c| c.label.as_str()),
            Some("cargo test …")
        );
        assert_eq!(glance.agents.len(), 1);
        assert_eq!(glance.agents[0].label, "Find calls");
        assert_eq!(glance.target, Some(2));
        assert!(glance.is_live());
    }

    #[test]
    fn an_idle_session_has_nothing_to_show() {
        let mut model = test_session();
        model.status = Status::Idle;
        model.entries = vec![tool(
            1,
            "Bash",
            ToolCall::Command {
                command: "ls".into(),
                description: None,
                background: false,
            },
            ToolState::Done,
        )];
        let glance = glance(&model);
        assert_eq!(glance.state, GlanceState::Idle);
        assert_eq!(glance.command, None);
        assert_eq!(glance.target, None);
        assert!(!glance.is_live());
        // The agent lives on, but its last turn failed.
        model.entries.push(Entry {
            id: 2,
            kind: EntryKind::TurnEnd(flux_agent::TurnSummary {
                duration: Duration::from_secs(3),
                cost_usd: 0.,
                is_error: true,
                reason: None,
                errors: Vec::new(),
                new_lsp_errors: None,
            }),
        });
        assert_eq!(super::glance(&model).state, GlanceState::Failed);
        model.status = Status::Exited { code: Some(1) };
        assert_eq!(super::glance(&model).state, GlanceState::Failed);
        model.status = Status::Exited { code: Some(0) };
        assert_eq!(super::glance(&model).state, GlanceState::Stopped);
    }

    #[test]
    fn clocks_read_short() {
        assert_eq!(compact_elapsed(Duration::from_secs(12)), "12 s");
        assert_eq!(compact_elapsed(Duration::from_secs(150)), "2 min");
        assert_eq!(compact_elapsed(Duration::from_secs(7300)), "2 h");
    }

    #[test]
    fn the_phrase_tells_what_runs_now() {
        let mut model = test_session();
        model.status = Status::Working {
            since: Instant::now(),
            activity: Activity::Tool("Read".into()),
        };
        model.entries = vec![tool(
            1,
            "Read",
            ToolCall::Read {
                path: PathBuf::from("/project/src/config.rs"),
                offset: None,
                limit: None,
            },
            ToolState::Running,
        )];
        let reading = phrase(&model, None);
        assert_eq!(reading.tone, Tone::Accent);
        assert!(
            reading.text.starts_with("Reading config.rs · "),
            "{reading:?}"
        );

        model.entries.push(tool(
            2,
            "Bash",
            ToolCall::Command {
                command: "cargo test parse_config".into(),
                description: Some("Run the config tests".into()),
                background: false,
            },
            ToolState::Running,
        ));
        assert!(
            phrase(&model, None)
                .text
                .starts_with("Run the config tests · ")
        );
        model.entries[1] = tool(
            2,
            "Bash",
            ToolCall::Command {
                command: "cargo test parse_config\n--quiet".into(),
                description: None,
                background: false,
            },
            ToolState::Running,
        );
        assert!(
            phrase(&model, None)
                .text
                .starts_with("Running cargo test parse_config")
        );
        model.entries.push(tool(
            3,
            "Agent",
            ToolCall::Subagent {
                description: "Find calls".into(),
                subagent_type: None,
                prompt: "…".into(),
                background: false,
            },
            ToolState::Running,
        ));
        assert!(phrase(&model, None).text.starts_with("Agent: Find calls"));
        model.entries.push(tool(
            4,
            "Edit",
            ToolCall::Edit {
                path: PathBuf::from("/project/src/main.rs"),
                old: "a".into(),
                new: "b".into(),
                replace_all: false,
            },
            ToolState::Running,
        ));
        assert!(phrase(&model, None).text.starts_with("Editing main.rs"));
        // A tool of a plugin without the server's prefix.
        let title = "suggest_note".into();
        model.entries.push(tool(
            5,
            "mcp__flux__suggest_note",
            ToolCall::Other { title },
            ToolState::Running,
        ));
        assert!(
            phrase(&model, None)
                .text
                .starts_with("Running suggest_note")
        );
    }

    #[test]
    fn an_idle_session_reads_ready_or_done() {
        let mut model = test_session();
        model.status = Status::Idle;
        assert_eq!(phrase(&model, None).text, "Ready");
        let done = phrase(&model, Some(Instant::now()));
        assert_eq!((done.text.as_str(), done.tone), ("Done", Tone::Success));
        model.entries.push(Entry {
            id: 9,
            kind: EntryKind::TurnEnd(flux_agent::session::TurnSummary {
                duration: Duration::from_secs(1),
                cost_usd: 0.,
                is_error: false,
                reason: None,
                errors: Vec::new(),
                new_lsp_errors: None,
            }),
        });
        assert_eq!(phrase(&model, None).text, "");
        model.status = Status::Exited { code: Some(1) };
        assert_eq!(phrase(&model, None).tone, Tone::Error);
        assert_eq!(host("https://docs.rs/gpui/latest?x=1"), "docs.rs");
    }
}
