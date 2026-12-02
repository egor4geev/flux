//! Flux's in-process MCP server for Claude (re-exported from [`flux_agent::mcp`]).

pub use flux_agent::mcp::{
    MAX_TOOL_NAME, McpReply, McpServer, SERVER, ToolOutput, ToolSpec, flux_tool,
};

/// Claude's qualified MCP tool name: `mcp__flux__<tool>`.
pub fn tool_name(tool: &str) -> String {
    flux_agent::mcp::claude_tool_name(tool)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sample_server() -> McpServer {
        McpServer::new(vec![ToolSpec {
            name: "get_diagnostics".into(),
            title: "Get Diagnostics".into(),
            description: "Problems".into(),
            input_schema: json!({ "type": "object", "properties": {} }),
            read_only: true,
            self_confirm: false,
        }])
    }

    #[test]
    fn answers_the_handshake_and_the_tool_list() {
        let server = sample_server();
        let McpReply::Respond(init) = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "initialize",
            "params": { "protocolVersion": "2025-11-25" },
        })) else {
            panic!("expected respond");
        };
        assert_eq!(init["result"]["serverInfo"]["name"], SERVER);
        let McpReply::Respond(list) = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 2,
            "method": "tools/list",
        })) else {
            panic!("expected respond");
        };
        assert_eq!(list["result"]["tools"][0]["name"], "get_diagnostics");
        assert!(matches!(
            server.handle(&json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })),
            McpReply::Notification
        ));
    }

    #[test]
    fn a_call_goes_to_the_window_and_comes_back_as_content() {
        let server = sample_server();
        let McpReply::Call {
            id,
            name,
            arguments,
            ..
        } = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 7,
            "method": "tools/call",
            "params": { "name": "get_diagnostics", "arguments": { "path": "a.rs" } },
        }))
        else {
            panic!("expected call");
        };
        assert_eq!(name, "get_diagnostics");
        assert_eq!(arguments["path"], "a.rs");
        let reply = McpServer::result(&id, &ToolOutput::text("ok"));
        assert_eq!(reply["result"]["content"][0]["text"], "ok");
        assert_eq!(reply["result"]["isError"], false);
    }

    #[test]
    fn a_plugin_tool_call_keeps_its_tool_use_id() {
        let server = sample_server();
        let McpReply::Call { tool_use_id, .. } = server.handle(&json!({
            "jsonrpc": "2.0",
            "id": 9,
            "method": "tools/call",
            "params": {
                "name": "get_diagnostics",
                "arguments": {},
                "_meta": { "claudecode/toolUseId": "toolu_42" },
            },
        })) else {
            panic!("expected call");
        };
        assert_eq!(tool_use_id.as_deref(), Some("toolu_42"));
    }

    #[test]
    fn names_of_flux_tools() {
        assert_eq!(tool_name("open_file"), "mcp__flux__open_file");
        assert_eq!(flux_tool("mcp__flux__open_file"), Some("open_file"));
        assert_eq!(flux_tool("mcp__other__open_file"), None);
    }
}
