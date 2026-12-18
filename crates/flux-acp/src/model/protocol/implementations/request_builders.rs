//! The params of the requests to the agent and the responses to its own requests.

use std::path::{Path, PathBuf};

use base64::Engine;
use flux_agent::UserInput;
use flux_agent::mcp_bridge::McpServerEntry;
use serde_json::{Value, json};

// --- Request builders ---

pub fn initialize_params(client_version: &str) -> Value {
    json!({
        "protocolVersion": 1,
        "clientInfo": {
            "name": "flux",
            "version": client_version,
        },
        "clientCapabilities": {
            "elicitation": {
                "form": {}
            }
        }
    })
}

pub fn session_new_params(
    cwd: &Path,
    mcp_servers: &[McpServerEntry],
    additional_dirs: &[PathBuf],
    system_prompt_append: Option<&str>,
) -> Value {
    let servers: Vec<Value> = mcp_servers.iter().map(McpServerEntry::to_json).collect();
    let mut params = json!({
        "cwd": cwd.to_string_lossy(),
        "mcpServers": servers,
    });
    if !additional_dirs.is_empty() {
        let dirs: Vec<String> = additional_dirs
            .iter()
            .map(|dir| dir.to_string_lossy().into_owned())
            .collect();
        params["additionalDirectories"] = json!(dirs);
    }
    if let Some(append) = system_prompt_append.filter(|s| !s.trim().is_empty()) {
        params["_meta"] = json!({
            "antigravity": {
                "systemPrompt": { "append": append }
            }
        });
    }
    params
}

pub fn session_load_params(session_id: &str, cwd: &Path, mcp_servers: &[McpServerEntry]) -> Value {
    let servers: Vec<Value> = mcp_servers.iter().map(McpServerEntry::to_json).collect();
    json!({
        "sessionId": session_id,
        "cwd": cwd.to_string_lossy(),
        "mcpServers": servers,
    })
}

pub fn session_resume_params(
    session_id: &str,
    cwd: &Path,
    mcp_servers: &[McpServerEntry],
) -> Value {
    session_load_params(session_id, cwd, mcp_servers)
}

pub fn session_list_params(cwd: Option<&Path>) -> Value {
    match cwd {
        Some(cwd) => json!({ "cwd": cwd.to_string_lossy() }),
        None => json!({}),
    }
}

pub fn session_close_params(session_id: &str) -> Value {
    json!({ "sessionId": session_id })
}

pub fn session_cancel_params(session_id: &str) -> Value {
    json!({ "sessionId": session_id })
}

pub fn set_config_option_params(session_id: &str, config_id: &str, value: &str) -> Value {
    json!({
        "sessionId": session_id,
        "configId": config_id,
        "value": value,
    })
}

pub fn prompt_params(session_id: &str, input: &UserInput) -> Value {
    let mut blocks = Vec::new();
    if !input.text.is_empty() || input.images.is_empty() {
        blocks.push(json!({
            "type": "text",
            "text": input.text,
        }));
    }
    for image in &input.images {
        let data = base64::engine::general_purpose::STANDARD.encode(image.data.load());
        blocks.push(json!({
            "type": "image",
            "mimeType": image.media_type,
            "data": data,
        }));
    }
    json!({
        "sessionId": session_id,
        "prompt": blocks,
    })
}

pub fn permission_selected_response(option_id: &str) -> Value {
    json!({
        "outcome": {
            "outcome": "selected",
            "optionId": option_id,
        }
    })
}

pub fn permission_cancelled_response() -> Value {
    json!({
        "outcome": {
            "outcome": "cancelled",
        }
    })
}

pub fn elicitation_accept_response(content: Value) -> Value {
    json!({
        "action": "accept",
        "content": content,
    })
}

pub fn elicitation_decline_response() -> Value {
    json!({
        "action": "decline",
    })
}
