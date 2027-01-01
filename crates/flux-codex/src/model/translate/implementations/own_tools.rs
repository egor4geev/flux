//! Codex's own question before a tool of an MCP server (`PROTOCOL.md`, "Approval of MCP tools"). It
//! asks about every tool that isn't marked as read-only, those of Flux too.

use std::path::Path;

use flux_agent::ToolSpec;
use flux_agent::mcp::SERVER;
use serde_json::{Value, json};

use crate::model::translate::CodexTranslator;

impl CodexTranslator {
    /// For a live session in the project `cwd` that has the `tools` of Flux.
    pub fn for_session(cwd: &Path, tools: &[ToolSpec]) -> Self {
        let let_through = tools.iter().filter(|it| it.read_only || it.self_confirm);
        CodexTranslator {
            cwd: Some(cwd.to_path_buf()),
            own_tools: let_through.map(|it| it.name.clone()).collect(),
            ..Self::default()
        }
    }

    /// The answer to `mcpServer/elicitation/request`. A tool of Flux goes on: it only reads, or Flux
    /// asks the user with a card of its own. The rest is declined: Flux shows no forms of servers.
    pub(in crate::model::translate) fn answer_elicitation(&self, params: &Value) -> Value {
        let about = &params["_meta"];
        let is_own_tool = params["serverName"] == SERVER
            && about["codex_approval_kind"] == "mcp_tool_call"
            && (about["tool_name"].as_str()).is_some_and(|tool| self.own_tools.contains(tool));
        match is_own_tool {
            true => json!({ "action": "accept", "content": {} }),
            false => json!({ "action": "decline" }),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::translate::RequestAction;

    fn tool(name: &str, read_only: bool, self_confirm: bool) -> ToolSpec {
        ToolSpec {
            name: name.into(),
            title: name.into(),
            description: String::new(),
            input_schema: json!({ "type": "object", "properties": {} }),
            read_only,
            self_confirm,
        }
    }

    /// What Codex CLI 0.178 sends before a tool that isn't marked as read-only.
    fn question(server: &str, tool: &str) -> Value {
        json!({
            "threadId": "thread", "turnId": "turn", "serverName": server, "environmentId": null,
            "mode": "form",
            "_meta": {
                "codex_approval_kind": "mcp_tool_call",
                "persist": ["session", "always"],
                "tool_name": tool,
                "tool_annotations": { "readOnlyHint": false },
                "tool_title": "Start Debugging",
                "tool_description": "Starts a program under the debugger.",
                "tool_params": { "config_id": "proj-1" },
                "tool_params_display": [
                    { "name": "config_id", "value": "proj-1", "display_name": "config_id" }
                ],
            },
            "message": format!("Allow the {server} MCP server to run tool \"{tool}\"?"),
            "requestedSchema": { "type": "object", "properties": {} },
        })
    }

    fn action(translator: &mut CodexTranslator, params: &Value) -> String {
        let method = "mcpServer/elicitation/request";
        match translator.translate_request(json!(0), method, params) {
            RequestAction::AutoRespond { rpc_id, result } => {
                assert_eq!(rpc_id, 0);
                result["action"].as_str().unwrap().to_owned()
            }
            RequestAction::EmitEvents(events) => panic!("a card: {events:?}"),
        }
    }

    #[test]
    fn codex_lets_through_the_tools_flux_answers_for() {
        let tools = [
            tool("run_list_configs", true, false),
            tool("debug_launch", false, true),
            tool("reload_board", false, false),
        ];
        let mut translator = CodexTranslator::for_session(Path::new("/project"), &tools);
        let mut asked = |server, name| action(&mut translator, &question(server, name));
        assert_eq!(asked("flux", "debug_launch"), "accept");
        assert_eq!(asked("flux", "run_list_configs"), "accept");
        // Nobody would ask the user about this one.
        assert_eq!(asked("flux", "reload_board"), "decline");
        assert_eq!(asked("flux", "unknown"), "decline");
        // A server of the user's own, with a tool of the same name.
        assert_eq!(asked("other", "debug_launch"), "decline");
    }

    #[test]
    fn a_form_of_a_server_is_declined() {
        let tools = [tool("debug_launch", false, true)];
        let mut translator = CodexTranslator::for_session(Path::new("/project"), &tools);
        let mut form = question("flux", "debug_launch");
        form["_meta"]["codex_approval_kind"] = json!("something_else");
        assert_eq!(action(&mut translator, &form), "decline");
        form["_meta"] = Value::Null;
        assert_eq!(action(&mut translator, &form), "decline");
        // Without tools of Flux (they are off in the settings) none goes through.
        let params = question("flux", "debug_launch");
        assert_eq!(action(&mut CodexTranslator::new(), &params), "decline");
    }
}
