use std::path::Path;

use flux_agent::Session;

use crate::i18n::tr;

/// The entry of the tool call that runs the background task `task_id`, at any depth (an agent a
/// subagent started), and whether it is an Agent call.
pub(in crate::agents) fn task_call(
    model: &Session,
    entries: &[flux_agent::Entry],
    task_id: &str,
) -> Option<(flux_agent::EntryId, bool)> {
    entries.iter().find_map(|entry| match &entry.kind {
        flux_agent::EntryKind::Tool(tool) if model.task_id(&tool.tool_use_id) == Some(task_id) => {
            Some((
                entry.id,
                matches!(tool.call, flux_agent::ToolCall::Subagent { .. }),
            ))
        }
        flux_agent::EntryKind::Tool(tool) => task_call(model, &tool.children, task_id),
        _ => None,
    })
}

/// Why an edit doesn't apply, in the interface language (the reasons of `flux_agent::edits`).
pub(in crate::agents) fn reason_text(reason: &str) -> String {
    match reason {
        "The file doesn't exist" => tr("The file doesn't exist").to_string(),
        "The edit has no text to replace" => tr("The edit has no text to replace").to_string(),
        "The text to replace isn't in the file any more" => {
            tr("The text to replace isn't in the file any more").to_string()
        }
        "The text to replace occurs more than once" => {
            tr("The text to replace occurs more than once").to_string()
        }
        other => other.to_string(),
    }
}

pub(in crate::agents) fn file_name(path: &Path) -> String {
    path.file_name()
        .map(|name| name.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    use std::path::PathBuf;

    #[test]
    fn edit_labels_keep_unknown_reasons_and_use_the_file_name() {
        assert_eq!(reason_text("custom reason"), "custom reason");
        assert_eq!(file_name(Path::new("src/main.rs")), "main.rs");
    }

    /// A session with a background command and a background subagent running.
    fn both_in_the_background() -> Session {
        use flux_agent::session::TaskProgress;
        use flux_agent::{AgentEvent, AgentId, BackgroundTask, ToolCall, ToolState};

        let mut session = Session::new(AgentId::from("claude"), PathBuf::from("/project"));
        session.apply_event(AgentEvent::ToolStart {
            tool_use_id: "toolu_01LNr7KzigqJ84jnT4vDKUYs".into(),
            parent: None,
            name: "Bash".into(),
            call: ToolCall::Command {
                command: "sleep 30".into(),
                description: Some("Wait in background".into()),
                background: true,
            },
            input: json!({"command": "sleep 30", "run_in_background": true}),
            state: ToolState::Running,
            activity_label: None,
        });
        session.apply_event(AgentEvent::ToolTaskProgress {
            task_id: "b4e752g0b".into(),
            tool_use_id: Some("toolu_01LNr7KzigqJ84jnT4vDKUYs".into()),
            progress: TaskProgress {
                background: true,
                status: Some("running".into()),
                ..Default::default()
            },
        });
        session.apply_event(AgentEvent::ToolStart {
            tool_use_id: "toolu_01S794YQDpAcvdg1Mq21yzH8".into(),
            parent: None,
            name: "Agent".into(),
            call: ToolCall::Subagent {
                description: "Explore codebase".into(),
                subagent_type: Some("Explore".into()),
                prompt: "Find files".into(),
                background: true,
            },
            input: json!({"description": "Explore codebase", "run_in_background": true}),
            state: ToolState::Running,
            activity_label: None,
        });
        session.apply_event(AgentEvent::ToolTaskProgress {
            task_id: "a344fb693c7c029ca".into(),
            tool_use_id: Some("toolu_01S794YQDpAcvdg1Mq21yzH8".into()),
            progress: TaskProgress {
                background: true,
                status: Some("running".into()),
                ..Default::default()
            },
        });
        session.apply_event(AgentEvent::BackgroundTasksUpdated(vec![
            BackgroundTask {
                task_id: "b4e752g0b".into(),
                description: "Wait in background".into(),
                task_type: "local_bash".into(),
            },
            BackgroundTask {
                task_id: "a344fb693c7c029ca".into(),
                description: "Explore codebase".into(),
                task_type: "local_agent".into(),
            },
        ]));
        session
    }

    #[test]
    fn background_tasks_lead_to_their_calls() {
        let session = both_in_the_background();
        let tasks: Vec<_> = session
            .background
            .iter()
            .map(|task| (task.task_id.as_str(), task.task_type.as_str()))
            .collect();
        assert_eq!(
            tasks,
            [
                ("b4e752g0b", "local_bash"),
                ("a344fb693c7c029ca", "local_agent")
            ]
        );
        let call = |task_id| {
            let (entry, agent) = task_call(&session, &session.entries, task_id)?;
            let tool = crate::agents::transcript::find_tool(&session.entries, entry)?;
            Some((tool.tool_use_id.clone(), agent))
        };
        assert_eq!(
            call("a344fb693c7c029ca"),
            Some(("toolu_01S794YQDpAcvdg1Mq21yzH8".to_string(), true))
        );
        assert_eq!(
            call("b4e752g0b"),
            Some(("toolu_01LNr7KzigqJ84jnT4vDKUYs".to_string(), false))
        );
        assert_eq!(call("unknown"), None);
    }
}
