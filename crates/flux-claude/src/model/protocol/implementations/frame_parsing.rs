//! Reading: a line of the CLI's stdout into a frame, tolerant of what newer versions add.

use serde_json::Value;

use crate::api::{Incoming, Message, System};
use crate::model::protocol::{
    Block, BlockStart, CliRequest, Image, Init, Lifecycle, SessionState, StreamEvent, StreamKind,
    TaskEvent, ToolPermission, TurnResult,
};
use crate::types::{
    BackgroundTask, Effort, ModelOption, PermissionMode, SlashCommand, command_from_json,
    model_from_json, rate_limits_from_event,
};

/// One line of stdout; `None` for a line that isn't JSON (the CLI may print a warning).
pub fn parse_line(line: &str) -> Option<Incoming> {
    let value: Value = serde_json::from_str(line.trim()).ok()?;
    Some(parse(value))
}

/// A frame by its `type` (and `subtype`).
pub fn parse(value: Value) -> Incoming {
    match value["type"].as_str().unwrap_or("") {
        "system" => Incoming::System(parse_system(&value)),
        "stream_event" => Incoming::Stream(parse_stream(&value)),
        "assistant" => Incoming::Assistant(parse_message(&value)),
        "user" => Incoming::User(parse_message(&value)),
        "result" => Incoming::Result(parse_result(&value)),
        "rate_limit_event" => {
            Incoming::RateLimit(rate_limits_from_event(&value["rate_limit_info"]))
        }
        "command_lifecycle" => match lifecycle(value["state"].as_str()) {
            Some(state) => Incoming::Lifecycle {
                message: text(&value["command_uuid"]),
                state,
            },
            None => Incoming::Unknown(value),
        },
        "control_request" => Incoming::Request {
            id: text(&value["request_id"]),
            request: parse_cli_request(&value["request"]),
        },
        "control_response" => {
            let response = &value["response"];
            let id = text(&response["request_id"]);
            let result = if response["subtype"] == "error" {
                Err(response["error"]
                    .as_str()
                    .unwrap_or("The request failed")
                    .to_string())
            } else {
                Ok(response["response"].clone())
            };
            Incoming::Response { id, result }
        }
        "control_cancel_request" => Incoming::Cancel {
            id: text(&value["request_id"]),
        },
        "keep_alive" => Incoming::KeepAlive,
        _ => Incoming::Unknown(value),
    }
}

fn lifecycle(state: Option<&str>) -> Option<Lifecycle> {
    Some(match state? {
        "queued" => Lifecycle::Queued,
        "started" => Lifecycle::Started,
        "completed" => Lifecycle::Completed,
        "cancelled" => Lifecycle::Cancelled,
        _ => return None,
    })
}

fn parse_system(value: &Value) -> System {
    let subtype = value["subtype"].as_str().unwrap_or("");
    match subtype {
        "init" => System::Init(Init {
            session_id: text(&value["session_id"]),
            model: text(&value["model"]),
            permission_mode: value["permissionMode"]
                .as_str()
                .and_then(PermissionMode::from_wire),
            effort: value["effort"].as_str().and_then(Effort::from_wire),
            version: text(&value["claude_code_version"]),
            cwd: text(&value["cwd"]),
            tools: strings(&value["tools"]),
            terminal_commands: strings(&value["terminal_slash_commands"]),
            mcp_servers: value["mcp_servers"]
                .as_array()
                .map(|servers| {
                    servers
                        .iter()
                        .map(|server| (text(&server["name"]), text(&server["status"])))
                        .collect()
                })
                .unwrap_or_default(),
            capabilities: strings(&value["capabilities"]),
        }),
        "status" => System::Status {
            status: value["status"].as_str().map(str::to_string),
            permission_mode: value["permissionMode"]
                .as_str()
                .and_then(PermissionMode::from_wire),
        },
        "session_state_changed" => match value["state"].as_str() {
            Some("idle") => System::State(SessionState::Idle),
            Some("running") => System::State(SessionState::Running),
            Some("requires_action") => System::State(SessionState::RequiresAction),
            _ => other(subtype, value),
        },
        "thinking_tokens" => {
            System::ThinkingTokens(value["estimated_tokens"].as_u64().unwrap_or(0))
        }
        "compact_boundary" => {
            let metadata = &value["compact_metadata"];
            System::Compacted {
                trigger: metadata["trigger"].as_str().unwrap_or("auto").to_string(),
                pre_tokens: metadata["pre_tokens"].as_u64(),
                post_tokens: metadata["post_tokens"].as_u64(),
            }
        }
        "task_started" | "task_progress" | "task_updated" | "task_notification" => {
            let usage = &value["usage"];
            System::Task(TaskEvent {
                kind: subtype.to_string(),
                task_id: text(&value["task_id"]),
                tool_use_id: optional(&value["tool_use_id"]),
                description: optional(&value["description"]),
                task_type: optional(&value["task_type"]),
                status: optional(&value["status"]).or_else(|| optional(&value["patch"]["status"])),
                summary: optional(&value["summary"]),
                last_tool: optional(&value["last_tool_name"]),
                tokens: usage["total_tokens"].as_u64(),
                tool_uses: usage["tool_uses"].as_u64(),
                background: value["is_backgrounded"].as_bool().unwrap_or(false),
            })
        }
        "background_tasks_changed" => System::BackgroundTasks(
            value["tasks"]
                .as_array()
                .map(|tasks| {
                    tasks
                        .iter()
                        .map(|task| BackgroundTask {
                            task_id: text(&task["task_id"]),
                            task_type: text(&task["task_type"]),
                            description: text(&task["description"]),
                        })
                        .collect()
                })
                .unwrap_or_default(),
        ),
        "permission_denied" => System::PermissionDenied {
            tool_use_id: text(&value["tool_use_id"]),
            tool_name: text(&value["tool_name"]),
            message: text(&value["message"]),
        },
        "session_title_changed" => System::Title(text(&value["title"])),
        "commands_changed" => System::Commands(commands(&value["commands"])),
        "api_retry" => System::ApiRetry {
            attempt: value["attempt"].as_u64().unwrap_or(0) as u32,
            max_retries: value["max_retries"].as_u64().unwrap_or(0) as u32,
            delay_ms: value["retry_delay_ms"].as_u64().unwrap_or(0),
            error: optional(&value["error"]),
        },
        "notification" => System::Notice {
            level: value["priority"].as_str().unwrap_or("info").to_string(),
            text: text(&value["text"]),
        },
        "informational" => System::Notice {
            level: value["level"].as_str().unwrap_or("info").to_string(),
            text: text(&value["content"]),
        },
        _ => other(subtype, value),
    }
}

fn other(subtype: &str, value: &Value) -> System {
    System::Other {
        subtype: subtype.to_string(),
        raw: value.clone(),
    }
}

/// The slash commands of `initialize` or `commands_changed`.
pub fn commands(value: &Value) -> Vec<SlashCommand> {
    value
        .as_array()
        .map(|commands| commands.iter().filter_map(command_from_json).collect())
        .unwrap_or_default()
}

/// The models of `initialize` or `list_models`.
pub fn models(value: &Value) -> Vec<ModelOption> {
    value
        .as_array()
        .map(|models| models.iter().filter_map(model_from_json).collect())
        .unwrap_or_default()
}

fn parse_stream(value: &Value) -> StreamEvent {
    let event = &value["event"];
    let index = event["index"].as_u64().unwrap_or(0) as usize;
    let kind = match event["type"].as_str().unwrap_or("") {
        "message_start" => StreamKind::MessageStart {
            message_id: text(&event["message"]["id"]),
        },
        "content_block_start" => {
            let block = &event["content_block"];
            StreamKind::BlockStart {
                index,
                block: match block["type"].as_str().unwrap_or("") {
                    "text" => BlockStart::Text,
                    "thinking" => BlockStart::Thinking,
                    "tool_use" => BlockStart::ToolUse {
                        id: text(&block["id"]),
                        name: text(&block["name"]),
                    },
                    _ => BlockStart::Other,
                },
            }
        }
        "content_block_delta" => {
            let delta = &event["delta"];
            match delta["type"].as_str().unwrap_or("") {
                "text_delta" => StreamKind::TextDelta {
                    index,
                    text: text(&delta["text"]),
                },
                "thinking_delta" => StreamKind::ThinkingDelta {
                    index,
                    text: text(&delta["thinking"]),
                },
                "input_json_delta" => StreamKind::InputDelta {
                    index,
                    json: text(&delta["partial_json"]),
                },
                _ => StreamKind::Other,
            }
        }
        "content_block_stop" => StreamKind::BlockStop { index },
        "message_delta" => StreamKind::MessageDelta {
            stop_reason: optional(&event["delta"]["stop_reason"]),
        },
        "message_stop" => StreamKind::MessageStop,
        _ => StreamKind::Other,
    };
    StreamEvent {
        parent_tool_use_id: optional(&value["parent_tool_use_id"]),
        kind,
    }
}

fn parse_message(value: &Value) -> Message {
    let message = &value["message"];
    let content = match &message["content"] {
        Value::String(text) => vec![Block::Text(text.clone())],
        Value::Array(blocks) => blocks.iter().map(parse_block).collect(),
        _ => Vec::new(),
    };
    Message {
        uuid: optional(&value["uuid"]),
        parent_tool_use_id: optional(&value["parent_tool_use_id"]),
        message_id: optional(&message["id"]),
        content,
        tool_use_result: value
            .get("tool_use_result")
            .filter(|result| !result.is_null())
            .cloned(),
        aborted: value["aborted"].as_bool().unwrap_or(false),
        error: optional(&value["error"]),
        synthetic: message["model"] == "<synthetic>",
        replay: value["isReplay"].as_bool().unwrap_or(false),
        is_meta: value["isSynthetic"].as_bool().unwrap_or(false),
        // CLI 2.1.292 also lists calls that ran, with their `permission_decision` only.
        non_executed: value["tool_result_meta"]
            .as_array()
            .map(|meta| {
                meta.iter()
                    .filter_map(|item| {
                        let kind = item["non_execution_kind"].as_str()?;
                        (!kind.is_empty()).then(|| (text(&item["id"]), kind.to_string()))
                    })
                    .collect()
            })
            .unwrap_or_default(),
        raw: value.clone(),
    }
}

fn parse_block(block: &Value) -> Block {
    match block["type"].as_str().unwrap_or("") {
        "text" => Block::Text(text(&block["text"])),
        "thinking" => Block::Thinking(text(&block["thinking"])),
        "redacted_thinking" => Block::RedactedThinking,
        "tool_use" => Block::ToolUse {
            id: text(&block["id"]),
            name: text(&block["name"]),
            input: block["input"].clone(),
        },
        "tool_result" => {
            let (text, images) = match &block["content"] {
                Value::String(text) => (text.clone(), Vec::new()),
                Value::Array(parts) => {
                    let mut text = String::new();
                    let mut images = Vec::new();
                    for part in parts {
                        match part["type"].as_str() {
                            Some("text") => {
                                if !text.is_empty() {
                                    text.push('\n');
                                }
                                text.push_str(part["text"].as_str().unwrap_or(""));
                            }
                            Some("image") => images.extend(image(part)),
                            _ => {}
                        }
                    }
                    (text, images)
                }
                _ => (String::new(), Vec::new()),
            };
            Block::ToolResult {
                tool_use_id: self::text(&block["tool_use_id"]),
                text,
                images,
                is_error: block["is_error"].as_bool().unwrap_or(false),
            }
        }
        "image" => match image(block) {
            Some(image) => Block::Image(image),
            None => Block::Other(block.clone()),
        },
        _ => Block::Other(block.clone()),
    }
}

fn image(block: &Value) -> Option<Image> {
    let source = &block["source"];
    Some(Image {
        media_type: source["media_type"].as_str()?.to_string(),
        data: source["data"].as_str()?.to_string(),
    })
}

fn parse_result(value: &Value) -> TurnResult {
    // The main model's window: the largest one of the turn's models.
    let models = value["modelUsage"].as_object();
    let context_window = models.and_then(|models| {
        models
            .values()
            .filter_map(|usage| usage["contextWindow"].as_u64())
            .max()
    });
    let usage = &value["usage"];
    let context_tokens = usage["input_tokens"].as_u64().map(|input| {
        input
            + usage["cache_read_input_tokens"].as_u64().unwrap_or(0)
            + usage["cache_creation_input_tokens"].as_u64().unwrap_or(0)
    });
    TurnResult {
        subtype: text(&value["subtype"]),
        is_error: value["is_error"].as_bool().unwrap_or(false),
        text: optional(&value["result"]),
        duration_ms: value["duration_ms"].as_u64().unwrap_or(0),
        num_turns: value["num_turns"].as_u64().unwrap_or(0) as u32,
        total_cost_usd: value["total_cost_usd"].as_f64().unwrap_or(0.),
        terminal_reason: optional(&value["terminal_reason"]),
        context_window,
        context_tokens,
        errors: strings(&value["errors"]),
        local_command: optional(&value["local_command"]),
    }
}

fn parse_cli_request(request: &Value) -> CliRequest {
    match request["subtype"].as_str().unwrap_or("") {
        "can_use_tool" => CliRequest::CanUseTool(ToolPermission {
            tool_name: text(&request["tool_name"]),
            display_name: request["display_name"]
                .as_str()
                .or_else(|| request["tool_name"].as_str())
                .unwrap_or("")
                .to_string(),
            input: request["input"].clone(),
            tool_use_id: text(&request["tool_use_id"]),
            description: optional(&request["description"]),
            suggestions: request["permission_suggestions"]
                .as_array()
                .cloned()
                .unwrap_or_default(),
            blocked_path: optional(&request["blocked_path"]),
            reason: optional(&request["decision_reason"]),
            requires_user_interaction: request["requires_user_interaction"]
                .as_bool()
                .unwrap_or(false),
            default_to_no: request["default_to_no"].as_bool().unwrap_or(false),
            suppress_always_allow: request["suppress_always_allow_rule"]
                .as_bool()
                .unwrap_or(false),
            agent_id: optional(&request["agent_id"]),
            mcp_server: optional(&request["mcp_server"]["name"]),
        }),
        "hook_callback" => CliRequest::HookCallback {
            callback_id: text(&request["callback_id"]),
            input: request["input"].clone(),
        },
        "mcp_message" => CliRequest::McpMessage {
            server: text(&request["server_name"]),
            message: request["message"].clone(),
        },
        subtype => CliRequest::Other {
            subtype: subtype.to_string(),
            raw: request.clone(),
        },
    }
}

fn text(value: &Value) -> String {
    value.as_str().unwrap_or("").to_string()
}

fn optional(value: &Value) -> Option<String> {
    value
        .as_str()
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .map(|items| {
            items
                .iter()
                .filter_map(|item| Some(item.as_str()?.to_string()))
                .collect()
        })
        .unwrap_or_default()
}
