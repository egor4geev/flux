//! Flux's shared MCP server model (`flux`), serving editor tools (LSP diagnostics, navigation,
//! open files) and plugin tools (API 0.5+) to any agent.
//!
//! Claude receives it as an in-process SDK MCP server (`mcp__flux__<tool>`). ACP agents such as
//! Gemini receive it via a stdio bridge process configured in `session/new.mcpServers`
//! (`mcp_flux_<tool>`).

use base64::Engine as _;
use serde_json::{Value, json};

use crate::types::ImageAttachment;

/// Server name registered with every agent.
pub const SERVER: &str = "flux";

/// Default MCP protocol version echoed when a client omits one.
const PROTOCOL_VERSION: &str = "2025-11-25";

/// Longest combined tool name (`mcp__flux__...`) permitted by provider APIs.
pub const MAX_TOOL_NAME: usize = 64;

/// A tool an agent may call: Flux's own, or a plugin's (prefixed with the plugin name).
#[derive(Debug, Clone, PartialEq)]
pub struct ToolSpec {
    /// Tool name without the server prefix: `"get_diagnostics"`, `"fluxgram_read_chat"`.
    pub name: String,
    /// Human-readable title: `"Get Diagnostics"`.
    pub title: String,
    /// Description for the model.
    pub description: String,
    /// JSON Schema for the tool arguments.
    pub input_schema: Value,
    /// Read-only tools are auto-approved without a permission card.
    pub read_only: bool,
    /// Write tools that show their own confirmation card inside Flux (`tools.confirm`):
    /// auto-approved at the agent protocol layer so the user isn't prompted twice.
    pub self_confirm: bool,
}

/// Result returned from a Flux or plugin tool call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ToolOutput {
    pub text: String,
    /// Optional image blocks returned alongside `text` (MCP `image` content items, plugin API 0.10).
    pub images: Vec<ImageAttachment>,
    pub is_error: bool,
}

impl ToolOutput {
    pub fn text(text: impl Into<String>) -> Self {
        ToolOutput {
            text: text.into(),
            images: Vec::new(),
            is_error: false,
        }
    }

    pub fn error(text: impl Into<String>) -> Self {
        ToolOutput {
            text: text.into(),
            images: Vec::new(),
            is_error: true,
        }
    }

    pub fn with_images(mut self, images: Vec<ImageAttachment>) -> Self {
        self.images = images;
        self
    }
}

/// Action to take for an incoming JSON-RPC MCP message.
#[derive(Debug, Clone, PartialEq)]
pub enum McpReply {
    /// Respond immediately with this JSON-RPC object.
    Respond(Value),
    /// Notification that needs no response on a plain stdio transport (on Claude's control channel,
    /// wrap `{}` as a control response).
    Notification,
    /// Tool invocation delegated to the Flux window; reply later with [`McpServer::result`].
    Call {
        id: Value,
        name: String,
        arguments: Value,
        /// Optional tool-call ID tying the call to its step in the transcript.
        tool_use_id: Option<String>,
    },
}

/// Stateless JSON-RPC dispatcher for the `flux` MCP server.
#[derive(Debug, Clone, Default)]
pub struct McpServer {
    tools: Vec<ToolSpec>,
}

impl McpServer {
    pub fn new(tools: Vec<ToolSpec>) -> Self {
        McpServer { tools }
    }

    pub fn tools(&self) -> &[ToolSpec] {
        &self.tools
    }

    pub fn tool(&self, name: &str) -> Option<&ToolSpec> {
        self.tools.iter().find(|tool| tool.name == name)
    }

    pub fn handle(&self, message: &Value) -> McpReply {
        let method = message["method"].as_str().unwrap_or_default();
        let Some(id) = message.get("id").filter(|id| !id.is_null()).cloned() else {
            return McpReply::Notification;
        };
        match method {
            "initialize" => {
                let version = message["params"]["protocolVersion"]
                    .as_str()
                    .unwrap_or(PROTOCOL_VERSION);
                McpReply::Respond(success(
                    &id,
                    json!({
                        "protocolVersion": version,
                        "capabilities": { "tools": {} },
                        "serverInfo": { "name": SERVER, "version": env!("CARGO_PKG_VERSION") },
                    }),
                ))
            }
            "ping" => McpReply::Respond(success(&id, json!({}))),
            "tools/list" => {
                let tools: Vec<Value> = self
                    .tools
                    .iter()
                    .map(|tool| {
                        json!({
                            "name": tool.name,
                            "title": tool.title,
                            "description": tool.description,
                            "inputSchema": tool.input_schema,
                            "annotations": { "title": tool.title, "readOnlyHint": tool.read_only },
                        })
                    })
                    .collect();
                McpReply::Respond(success(&id, json!({ "tools": tools })))
            }
            "tools/call" => {
                let params = &message["params"];
                let name = params["name"].as_str().unwrap_or_default();
                if self.tool(name).is_none() {
                    return McpReply::Respond(McpServer::result(
                        &id,
                        &ToolOutput::error(format!("Flux has no tool {name}.")),
                    ));
                }
                let arguments = match &params["arguments"] {
                    Value::Null => json!({}),
                    arguments => arguments.clone(),
                };
                let tool_use_id = params["_meta"]["claudecode/toolUseId"]
                    .as_str()
                    .filter(|id| !id.is_empty())
                    .map(str::to_string);
                McpReply::Call {
                    id,
                    name: name.to_string(),
                    arguments,
                    tool_use_id,
                }
            }
            method => McpReply::Respond(json!({
                "jsonrpc": "2.0",
                "id": id,
                "error": { "code": -32601, "message": format!("Method not found: {method}") },
            })),
        }
    }

    /// Formats a finished tool call as a JSON-RPC result.
    pub fn result(id: &Value, output: &ToolOutput) -> Value {
        let mut content = Vec::with_capacity(1 + output.images.len());
        if !output.text.is_empty() || output.images.is_empty() {
            content.push(json!({ "type": "text", "text": output.text }));
        }
        for image in &output.images {
            content.push(json!({
                "type": "image",
                "data": base64::engine::general_purpose::STANDARD.encode(image.data.load()),
                "mimeType": image.media_type,
            }));
        }
        success(
            id,
            json!({
                "content": content,
                "isError": output.is_error,
            }),
        )
    }
}

fn success(id: &Value, result: Value) -> Value {
    json!({ "jsonrpc": "2.0", "id": id, "result": result })
}

/// Claude's qualified MCP tool name: `mcp__flux__get_diagnostics`.
pub fn claude_tool_name(tool: &str) -> String {
    format!("mcp__{SERVER}__{tool}")
}

/// ACP / Antigravity's qualified MCP tool name: `mcp_flux_get_diagnostics`.
pub fn acp_tool_name(tool: &str) -> String {
    format!("mcp_{SERVER}_{tool}")
}

/// Extracts the Flux tool name from either Claude's (`mcp__flux__<tool>`) or ACP's
/// (`mcp_flux_<tool>`) qualified naming.
pub fn flux_tool(name: &str) -> Option<&str> {
    name.strip_prefix("mcp__")
        .and_then(|rest| rest.strip_prefix(SERVER))
        .and_then(|rest| rest.strip_prefix("__"))
        .or_else(|| {
            name.strip_prefix("mcp_")
                .and_then(|rest| rest.strip_prefix(SERVER))
                .and_then(|rest| rest.strip_prefix('_'))
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_flux_tool_from_both_naming_conventions() {
        assert_eq!(
            flux_tool("mcp__flux__get_diagnostics"),
            Some("get_diagnostics")
        );
        assert_eq!(
            flux_tool("mcp_flux_get_diagnostics"),
            Some("get_diagnostics")
        );
        assert_eq!(flux_tool("mcp_other_tool"), None);
        assert_eq!(flux_tool("read_file"), None);
    }

    #[test]
    fn server_handles_initialize_list_and_call() {
        let server = McpServer::new(vec![ToolSpec {
            name: "ping_flux".into(),
            title: "Ping Flux".into(),
            description: "Checks connectivity.".into(),
            input_schema: json!({"type": "object", "properties": {}}),
            read_only: true,
            self_confirm: false,
        }]);
        assert!(matches!(
            server.handle(&json!({"jsonrpc": "2.0", "method": "notifications/initialized"})),
            McpReply::Notification
        ));
        assert!(matches!(
            server.handle(&json!({"jsonrpc": "2.0", "id": 1, "method": "server/discover"})),
            McpReply::Respond(v) if v["error"]["code"] == -32601
        ));
        assert!(matches!(
            server.handle(&json!({"jsonrpc": "2.0", "id": 2, "method": "tools/call", "params": {"name": "ping_flux"}})),
            McpReply::Call { name, .. } if name == "ping_flux"
        ));
    }

    #[test]
    fn result_serializes_text_and_image_blocks() {
        let output = ToolOutput::text("Video note storyboard (4 frames)").with_images(vec![
            ImageAttachment {
                media_type: "image/jpeg".into(),
                data: vec![0xff, 0xd8, 0xff].into(),
            },
        ]);
        let response = McpServer::result(&json!(7), &output);
        let content = response["result"]["content"].as_array().expect("content");
        assert_eq!(content.len(), 2);
        assert_eq!(content[0]["type"], "text");
        assert_eq!(content[0]["text"], "Video note storyboard (4 frames)");
        assert_eq!(content[1]["type"], "image");
        assert_eq!(content[1]["mimeType"], "image/jpeg");
        assert_eq!(content[1]["data"], "/9j/");
        assert_eq!(response["result"]["isError"], false);
    }
}
