//! Tool calls read from ACP updates: names, inputs, states, paths, kinds, results, the
//! permission cards' edits and texts, and the text of content blocks.

use std::path::{Path, PathBuf};

use flux_agent::edits::EditProposal;
use flux_agent::{
    FileDiff, Question, QuestionOption, TaskItem, TaskStatus, ToolCall, ToolResult, ToolState, mcp,
};
use serde_json::{Value, json};

// --- Tool classification & diff extraction ---

pub(in crate::model::translate) fn unwrap_lazy_mcp(input: &Value) -> Option<(String, Value)> {
    let server = input["ServerName"]
        .as_str()
        .or_else(|| input["server_name"].as_str())
        .or_else(|| input["server"].as_str())
        .filter(|s| !s.is_empty())?;
    let tool = input["ToolName"]
        .as_str()
        .or_else(|| input["tool_name"].as_str())
        .or_else(|| input["tool"].as_str())
        .filter(|s| !s.is_empty())?;
    let qualified = if server == mcp::SERVER {
        mcp::acp_tool_name(tool)
    } else if server.contains('_') {
        format!("mcp__{server}__{tool}")
    } else {
        format!("mcp_{server}_{tool}")
    };
    let args = match input.get("Arguments").or_else(|| input.get("arguments")) {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).unwrap_or_else(|_| json!({})),
        Some(v) if !v.is_null() => v.clone(),
        _ => json!({}),
    };
    Some((qualified, args))
}

fn split_generic_mcp(name: &str) -> Option<(&str, &str)> {
    if let Some(rest) = name.strip_prefix("mcp__")
        && let Some((server, tool)) = rest.split_once("__")
        && !server.is_empty()
        && !tool.is_empty()
    {
        return Some((server, tool));
    }
    if let Some(rest) = name.strip_prefix("mcp_")
        && let Some((server, tool)) = rest.split_once('_')
        && !server.is_empty()
        && !tool.is_empty()
    {
        return Some((server, tool));
    }
    None
}

pub(in crate::model::translate) fn tool_name(update: &Value) -> String {
    if let Some(name) = update["name"].as_str().filter(|s| !s.is_empty()) {
        return name.to_string();
    }
    if let Some(kind) = update["kind"].as_str().filter(|s| !s.is_empty()) {
        return kind.to_string();
    }
    "tool".to_string()
}

pub(in crate::model::translate) fn tool_input(update: &Value) -> Value {
    if let Some(raw) = update.get("rawInput").filter(|v| !v.is_null()) {
        raw.clone()
    } else if let Some(args) = update.get("args").filter(|v| !v.is_null()) {
        args.clone()
    } else {
        json!({})
    }
}

pub(in crate::model::translate) fn map_tool_state(status: &str) -> ToolState {
    match status {
        "pending" => ToolState::Waiting,
        "completed" => ToolState::Done,
        "failed" | "error" => ToolState::Failed,
        "cancelled" | "interrupted" => ToolState::Interrupted,
        _ => ToolState::Running,
    }
}

/// Returns true when a `write_file` call targets an agent-private artifact (e.g. Antigravity's
/// `implementation_plan.md` inside `~/.gemini/antigravity-cli/brain/<id>/`) rather than a user
/// workspace file (`PROTOCOL.md` §5.2).
pub fn is_artifact_write(name: &str, input: &Value, update: &Value) -> bool {
    if !matches!(name, "write_file" | "edit_file" | "Write" | "Edit") {
        return false;
    }
    if input.get("ArtifactMetadata").is_some_and(|v| !v.is_null()) {
        return true;
    }
    if let Some(path) = extract_tool_path(input, update) {
        let normalized = path.to_string_lossy().replace('\\', "/");
        if normalized.contains("/.gemini/antigravity-cli/brain/") {
            return true;
        }
    }
    false
}

fn extract_tool_path(input: &Value, update: &Value) -> Option<PathBuf> {
    let from_input = input["Path"]
        .as_str()
        .or_else(|| input["path"].as_str())
        .or_else(|| input["file_path"].as_str())
        .or_else(|| input["TargetFile"].as_str())
        .filter(|s| !s.is_empty());
    if let Some(path) = from_input {
        return Some(PathBuf::from(path));
    }
    update["locations"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|loc| loc["path"].as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

pub fn classify_tool_call(name: &str, update: &Value, input: &Value, artifact: bool) -> ToolCall {
    if artifact {
        let title = extract_tool_path(input, update)
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .map(|file| format!("Artifact {file}"))
            .unwrap_or_else(|| "Write artifact".to_string());
        return ToolCall::Other { title };
    }

    if let Some(flux_name) = mcp::flux_tool(name) {
        return ToolCall::Mcp {
            server: mcp::SERVER.to_string(),
            tool: flux_name.to_string(),
        };
    }

    // Generic `mcp__<server>__<tool>` or `mcp_<server>_<tool>` naming from ACP servers.
    if let Some((server, tool)) = split_generic_mcp(name) {
        return ToolCall::Mcp {
            server: server.to_string(),
            tool: tool.to_string(),
        };
    }

    let kind = update["kind"].as_str().unwrap_or_default();
    match (name, kind) {
        ("read_file" | "view_file" | "Read", _) | (_, "read") => ToolCall::Read {
            path: extract_tool_path(input, update).unwrap_or_default(),
            offset: input["StartLine"]
                .as_u64()
                .or_else(|| input["offset"].as_u64()),
            limit: input["EndLine"]
                .as_u64()
                .or_else(|| input["limit"].as_u64()),
        },
        ("edit_file" | "replace_file_content" | "multi_replace_file_content" | "Edit", _) => {
            ToolCall::Edit {
                path: extract_tool_path(input, update).unwrap_or_default(),
                old: input["Target"]
                    .as_str()
                    .or_else(|| input["old_string"].as_str())
                    .unwrap_or_default()
                    .to_string(),
                new: input["Replacement"]
                    .as_str()
                    .or_else(|| input["new_string"].as_str())
                    .unwrap_or_default()
                    .to_string(),
                replace_all: false,
            }
        }
        ("write_file" | "write_to_file" | "Write", _) => ToolCall::Write {
            path: extract_tool_path(input, update).unwrap_or_default(),
            content: input["Content"]
                .as_str()
                .or_else(|| input["content"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        (_, "edit") => ToolCall::Edit {
            path: extract_tool_path(input, update).unwrap_or_default(),
            old: String::new(),
            new: String::new(),
            replace_all: false,
        },
        ("run_command" | "Bash" | "bash", _) | (_, "execute") => ToolCall::Command {
            command: input["CommandLine"]
                .as_str()
                .or_else(|| input["command"].as_str())
                .or_else(|| update["title"].as_str())
                .unwrap_or_default()
                .to_string(),
            description: input["toolSummary"]
                .as_str()
                .or_else(|| input["description"].as_str())
                .map(str::to_string),
            background: input["IsDaemon"].as_bool().unwrap_or(false),
        },
        ("grep_search" | "Grep" | "ripgrep", _) | (_, "search") => {
            if let Some(query) = input["query"].as_str().filter(|_| name == "search_web") {
                ToolCall::WebSearch {
                    query: query.to_string(),
                }
            } else {
                ToolCall::Search {
                    pattern: input["Query"]
                        .as_str()
                        .or_else(|| input["pattern"].as_str())
                        .or_else(|| input["query"].as_str())
                        .unwrap_or_default()
                        .to_string(),
                    path: input["SearchPath"]
                        .as_str()
                        .or_else(|| input["path"].as_str())
                        .map(str::to_string),
                }
            }
        }
        ("find_by_name" | "glob" | "Glob", _) => ToolCall::Glob {
            pattern: input["Pattern"]
                .as_str()
                .or_else(|| input["pattern"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        ("search_web" | "WebSearch", _) => ToolCall::WebSearch {
            query: input["query"]
                .as_str()
                .or_else(|| input["Query"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        ("read_url_content" | "WebFetch", _) | (_, "fetch") => ToolCall::WebFetch {
            url: input["Url"]
                .as_str()
                .or_else(|| input["url"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        ("invoke_subagent", _) => ToolCall::Subagent {
            description: input["Role"]
                .as_str()
                .or_else(|| input["TypeName"].as_str())
                .unwrap_or("Subagent")
                .to_string(),
            subagent_type: input["TypeName"].as_str().map(str::to_string),
            prompt: input["Prompt"].as_str().unwrap_or_default().to_string(),
            background: false,
        },
        ("update_steps", _) => ToolCall::TodoWrite {
            todos: parse_update_steps(input).unwrap_or_default(),
        },
        ("ask_question", _) => ToolCall::AskUserQuestion {
            questions: parse_ask_question_input(input),
        },
        _ => {
            let title = update["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(name)
                .to_string();
            ToolCall::Other { title }
        }
    }
}

pub(in crate::model::translate) fn activity_label_for(call: &ToolCall, raw_name: &str) -> String {
    match call {
        ToolCall::Read { path, .. } => format!("Reading {}", short_name(path)),
        ToolCall::Edit { path, .. } | ToolCall::Write { path, .. } => {
            format!("Editing {}", short_name(path))
        }
        ToolCall::Command { description, .. } => description
            .clone()
            .unwrap_or_else(|| "Running command".to_string()),
        ToolCall::Search { .. } | ToolCall::Glob { .. } => "Searching".to_string(),
        ToolCall::WebFetch { .. } | ToolCall::WebSearch { .. } => "Searching web".to_string(),
        ToolCall::Subagent { description, .. } => description.clone(),
        ToolCall::Mcp { tool, .. } => format!("Running {tool}"),
        ToolCall::Other { title } => title.clone(),
        _ => raw_name.to_string(),
    }
}

fn short_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

pub(in crate::model::translate) fn extract_tool_result(
    update: &Value,
    state: ToolState,
    artifact: bool,
) -> Option<ToolResult> {
    if !matches!(
        state,
        ToolState::Done | ToolState::Failed | ToolState::Denied
    ) {
        return None;
    }

    let mut texts = Vec::new();
    let mut diffs = Vec::new();
    for item in update["content"].as_array().into_iter().flatten() {
        match item["type"].as_str().unwrap_or_default() {
            "content" => {
                let text = extract_text_content(&item["content"]);
                if !text.is_empty() {
                    texts.push(text);
                }
            }
            "text" => {
                if let Some(text) = item["text"].as_str().filter(|s| !s.is_empty()) {
                    texts.push(text.to_string());
                }
            }
            "diff" if !artifact && state == ToolState::Done => {
                if let Some(path) = item["path"].as_str().filter(|s| !s.is_empty()) {
                    let old_text = item["oldText"].as_str().map(str::to_string);
                    let new_text = item["newText"].as_str().unwrap_or_default().to_string();
                    diffs.push(FileDiff {
                        path: PathBuf::from(path),
                        old_text,
                        new_text,
                    });
                }
            }
            _ => {}
        }
    }

    let raw_output = update.get("rawOutput").filter(|v| !v.is_null());
    if texts.is_empty()
        && let Some(raw) = raw_output
    {
        if let Some(s) = raw.as_str().filter(|s| !s.is_empty()) {
            texts.push(s.to_string());
        } else if let Some(s) = raw["output"].as_str().filter(|s| !s.is_empty()) {
            texts.push(s.to_string());
        }
    }

    Some(ToolResult {
        text: texts.join("\n"),
        is_error: matches!(state, ToolState::Failed | ToolState::Denied),
        images: Vec::new(),
        diffs,
        structured: raw_output.and_then(flux_agent::session::slim_tool_result),
    })
}

pub(in crate::model::translate) fn extract_permission_edit(
    tool_call: &Value,
    raw_name: &str,
    input: &Value,
) -> Option<EditProposal> {
    // Prefer ACP's `content: [{ type: "diff", path, oldText?, newText }]` block.
    for item in tool_call["content"].as_array().into_iter().flatten() {
        if item["type"].as_str() == Some("diff")
            && let Some(path) = item["path"].as_str().filter(|s| !s.is_empty())
        {
            let old_text = item["oldText"].as_str();
            let new_text = item["newText"].as_str().unwrap_or_default();
            return Some(EditProposal::from_acp_diff(
                PathBuf::from(path),
                old_text,
                new_text,
            ));
        }
    }
    // Fallback to rawInput fields when a server omits the `content` diff block.
    if flux_agent::edits::is_edit_tool(raw_name)
        && let Some(path) = extract_tool_path(input, tool_call)
    {
        if let Some(content) = input["Content"]
            .as_str()
            .or_else(|| input["content"].as_str())
        {
            return Some(EditProposal::from_acp_diff(path, None, content));
        }
        if let (Some(target), Some(replacement)) = (
            input["Target"]
                .as_str()
                .or_else(|| input["old_string"].as_str()),
            input["Replacement"]
                .as_str()
                .or_else(|| input["new_string"].as_str()),
        ) {
            return Some(EditProposal::from_acp_diff(path, Some(target), replacement));
        }
    }
    None
}

pub(in crate::model::translate) fn permission_display_name(
    raw_name: &str,
    tool_call: &Value,
) -> String {
    if let Some(flux_name) = mcp::flux_tool(raw_name) {
        return format!("flux: {flux_name}");
    }
    if let Some((server, tool)) = split_generic_mcp(raw_name) {
        return format!("{server}: {tool}");
    }
    match raw_name {
        "run_command" => "Command".to_string(),
        "edit_file" => "Edit".to_string(),
        "write_file" => "Write".to_string(),
        other => tool_call["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(other)
            .to_string(),
    }
}

pub(in crate::model::translate) fn permission_description(
    raw_name: &str,
    input: &Value,
    tool_call: &Value,
) -> Option<String> {
    if raw_name == "run_command" {
        return input["CommandLine"]
            .as_str()
            .or_else(|| input["command"].as_str())
            .or_else(|| tool_call["title"].as_str())
            .map(str::to_string);
    }
    if let Some(summary) = input["toolSummary"].as_str().filter(|s| !s.is_empty()) {
        return Some(summary.to_string());
    }
    extract_tool_path(input, tool_call).map(|p| p.to_string_lossy().into_owned())
}

pub(in crate::model::translate) fn parse_update_steps(input: &Value) -> Option<Vec<TaskItem>> {
    let steps = input["steps"].as_array()?;
    let items: Vec<TaskItem> = steps
        .iter()
        .enumerate()
        .filter_map(|(idx, step)| {
            let subject = step["title"].as_str()?.trim().to_string();
            if subject.is_empty() {
                return None;
            }
            let status = TaskStatus::from_wire(step["status"].as_str().unwrap_or("pending"));
            Some(TaskItem {
                id: format!("step-{}", idx + 1),
                subject,
                active_form: None,
                status,
            })
        })
        .collect();
    Some(items)
}

fn parse_ask_question_input(input: &Value) -> Vec<Question> {
    input["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let question = item["question"].as_str()?.to_string();
            let multi_select = item["is_multi_select"].as_bool().unwrap_or(false);
            let options = item["options"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(idx, opt)| {
                    let label = opt.as_str()?.to_string();
                    Some(QuestionOption {
                        value: (idx + 1).to_string(),
                        label,
                        description: String::new(),
                        preview: None,
                    })
                })
                .collect();
            Some(Question {
                question,
                header: String::new(),
                options,
                multi_select,
            })
        })
        .collect()
}

pub(in crate::model::translate) fn extract_text_content(content: &Value) -> String {
    if let Some(s) = content.as_str() {
        return s.to_string();
    }
    if content["type"].as_str() == Some("text") {
        return content["text"].as_str().unwrap_or_default().to_string();
    }
    String::new()
}
