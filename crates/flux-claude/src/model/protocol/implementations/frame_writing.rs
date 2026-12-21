//! Writing: the frames Flux sends the CLI — user messages, control requests, answers.

use base64::Engine;
use serde_json::{Value, json};

use crate::model::protocol::HostRequest;
use crate::types::UserInput;

/// A user message (`uuid` — the id the CLI's lifecycle frames refer to).
pub fn user_message(uuid: &str, input: &UserInput) -> Value {
    let mut content = Vec::new();
    for image in &input.images {
        content.push(json!({
            "type": "image",
            "source": {
                "type": "base64",
                "media_type": image.media_type,
                "data": base64::engine::general_purpose::STANDARD.encode(image.data.load()),
            },
        }));
    }
    if !input.text.is_empty() || content.is_empty() {
        content.push(json!({ "type": "text", "text": input.text }));
    }
    let mut message = json!({
        "type": "user",
        "message": { "role": "user", "content": content },
        "parent_tool_use_id": null,
        "session_id": "",
        "uuid": uuid,
    });
    if let Some(priority) = input.priority {
        message["priority"] = Value::from(priority.wire());
    }
    message
}

/// A user message of plain text the host composed — the records of a `!` command (part 10.2).
/// `query: false` — context only: the CLI adds it to the conversation without a turn (it answers
/// with an empty `result`, `num_turns: 0`); `true` — Claude answers it, as any message.
pub fn context_message(uuid: &str, text: &str, query: bool) -> Value {
    let mut message = json!({
        "type": "user",
        "message": { "role": "user", "content": text },
        "parent_tool_use_id": null,
        "session_id": "",
        "uuid": uuid,
    });
    if !query {
        message["shouldQuery"] = Value::Bool(false);
    }
    message
}

/// A control request of the host.
pub fn control_request(id: &str, request: &HostRequest) -> Value {
    json!({ "type": "control_request", "request_id": id, "request": request.to_json() })
}

/// A successful answer to one of the CLI's requests.
pub fn control_success(id: &str, response: Value) -> Value {
    json!({
        "type": "control_response",
        "response": { "subtype": "success", "request_id": id, "response": response },
    })
}

/// A refusal of one of the CLI's requests (an unknown subtype, an MCP server Flux doesn't have).
pub fn control_error(id: &str, error: &str) -> Value {
    json!({
        "type": "control_response",
        "response": { "subtype": "error", "request_id": id, "error": error },
    })
}
