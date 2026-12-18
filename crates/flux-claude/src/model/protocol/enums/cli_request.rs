use serde_json::Value;

use crate::model::protocol::ToolPermission;

/// A request of the CLI to the host.
#[derive(Debug, Clone, PartialEq)]
pub enum CliRequest {
    /// A tool needs the user's permission (or, with `requires_user_interaction`, the user's
    /// answer: AskUserQuestion, ExitPlanMode).
    CanUseTool(ToolPermission),
    /// A hook Flux registered in `initialize`.
    HookCallback { callback_id: String, input: Value },
    /// A message to an in-process MCP server Flux registered ("sdk" servers).
    McpMessage { server: String, message: Value },
    /// Anything else (`elicitation`, `request_user_dialog`, newer ones): Flux declines.
    Other { subtype: String, raw: Value },
}
