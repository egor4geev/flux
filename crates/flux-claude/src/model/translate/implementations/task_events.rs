//! Subagents and background commands as task events: from a tool call and from `system/task_*`.

use flux_agent::factory::AgentEvent;
use flux_agent::session::{TaskProgress, TaskStatus};
use serde_json::Value;

use crate::model::translate::parse_todos;
use crate::protocol::TaskEvent;

pub(in crate::model::translate) fn task_event_from_call(
    name: &str,
    input: &Value,
) -> Option<AgentEvent> {
    match name {
        "TaskUpdate" => {
            let id = input["taskId"].as_str().unwrap_or("").to_string();
            let deleted = input["status"].as_str() == Some("deleted");
            let status = if deleted {
                None
            } else {
                input["status"].as_str().map(TaskStatus::from_wire)
            };
            Some(AgentEvent::TaskUpdated {
                id,
                status,
                deleted,
                subject: input["subject"].as_str().map(str::to_string),
                active_form: input["activeForm"].as_str().map(str::to_string),
            })
        }
        "TodoWrite" => Some(AgentEvent::TasksUpdated(parse_todos(input))),
        _ => None,
    }
}

pub(in crate::model::translate) fn translate_task_event(event: &TaskEvent) -> AgentEvent {
    AgentEvent::ToolTaskProgress {
        task_id: event.task_id.clone(),
        tool_use_id: event.tool_use_id.clone(),
        progress: TaskProgress {
            description: event.description.clone(),
            last_tool: event.last_tool.clone(),
            tokens: event.tokens,
            tool_uses: event.tool_uses,
            status: event.status.clone(),
            summary: event.summary.clone(),
            background: event.background,
        },
    }
}
