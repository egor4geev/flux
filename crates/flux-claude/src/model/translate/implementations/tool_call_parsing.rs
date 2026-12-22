//! Claude's tool calls into the shared model: the call itself, its todo list, its questions.

use std::path::PathBuf;

use flux_agent::session::{Question, QuestionOption, TaskItem, TaskStatus, ToolCall};
use serde_json::Value;

/// Parses a Claude Code tool call name and JSON input into a normalized [`ToolCall`].
pub fn parse_tool_call(name: &str, input: &Value) -> ToolCall {
    let text = |key: &str| input[key].as_str().unwrap_or("").to_string();
    let path = |key: &str| PathBuf::from(input[key].as_str().unwrap_or(""));
    match name {
        "Read" => ToolCall::Read {
            path: path("file_path"),
            offset: input["offset"].as_u64(),
            limit: input["limit"].as_u64(),
        },
        "Edit" => ToolCall::Edit {
            path: path("file_path"),
            old: text("old_string"),
            new: text("new_string"),
            replace_all: input["replace_all"].as_bool().unwrap_or(false),
        },
        "MultiEdit" => ToolCall::Edit {
            path: path("file_path"),
            old: String::new(),
            new: String::new(),
            replace_all: false,
        },
        "Write" => ToolCall::Write {
            path: path("file_path"),
            content: text("content"),
        },
        "NotebookEdit" => ToolCall::NotebookEdit {
            path: path("notebook_path"),
        },
        "Bash" => ToolCall::Command {
            command: text("command"),
            description: input["description"].as_str().map(str::to_string),
            background: input["run_in_background"].as_bool().unwrap_or(false),
        },
        "Grep" => ToolCall::Search {
            pattern: text("pattern"),
            path: input["path"].as_str().map(str::to_string),
        },
        "Glob" => ToolCall::Glob {
            pattern: text("pattern"),
        },
        "WebFetch" => ToolCall::WebFetch { url: text("url") },
        "WebSearch" => ToolCall::WebSearch {
            query: text("query"),
        },
        "Agent" | "Task" => ToolCall::Subagent {
            description: text("description"),
            subagent_type: input["subagent_type"].as_str().map(str::to_string),
            prompt: text("prompt"),
            background: input["run_in_background"].as_bool().unwrap_or(false),
        },
        "TaskCreate" => ToolCall::TaskCreate {
            subject: text("subject"),
        },
        "TaskUpdate" => ToolCall::TaskUpdate {
            task_id: text("taskId"),
            status: input["status"].as_str().map(str::to_string),
        },
        "TodoWrite" => ToolCall::TodoWrite {
            todos: parse_todos(input),
        },
        "AskUserQuestion" => ToolCall::AskUserQuestion {
            questions: parse_questions(input),
        },
        "ExitPlanMode" => ToolCall::ExitPlanMode { plan: text("plan") },
        "EnterPlanMode" => ToolCall::EnterPlanMode,
        "Skill" => ToolCall::Skill {
            name: text("skill"),
        },
        _ => match name
            .strip_prefix("mcp__")
            .and_then(|rest| rest.split_once("__"))
        {
            Some((server, tool)) => ToolCall::Mcp {
                server: server.to_string(),
                tool: tool.to_string(),
            },
            None => ToolCall::Other {
                title: name.to_string(),
            },
        },
    }
}

pub(in crate::model::translate) fn parse_todos(input: &Value) -> Vec<TaskItem> {
    input["todos"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, todo)| TaskItem {
            id: (index + 1).to_string(),
            subject: todo["content"].as_str().unwrap_or("").to_string(),
            active_form: todo["activeForm"].as_str().map(str::to_string),
            status: TaskStatus::from_wire(todo["status"].as_str().unwrap_or("")),
        })
        .collect()
}

/// Parses Claude's `AskUserQuestion` JSON input into [`Question`]s.
pub fn parse_questions(input: &Value) -> Vec<Question> {
    input["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|question| Question {
            question: question["question"].as_str().unwrap_or("").to_string(),
            header: question["header"].as_str().unwrap_or("").to_string(),
            options: question["options"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|option| {
                    let label = option["label"].as_str().unwrap_or("").to_string();
                    QuestionOption {
                        value: label.clone(),
                        label,
                        description: option["description"].as_str().unwrap_or("").to_string(),
                        preview: option["preview"].as_str().map(str::to_string),
                    }
                })
                .collect(),
            multi_select: question["multiSelect"].as_bool().unwrap_or(false),
        })
        .collect()
}
