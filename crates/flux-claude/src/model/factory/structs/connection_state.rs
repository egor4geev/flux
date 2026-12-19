use std::collections::HashMap;

use serde_json::Value;

use crate::translate::ClaudeTranslator;

#[derive(Default)]
pub(in crate::model::factory) struct ConnectionState {
    pub(in crate::model::factory) translator: ClaudeTranslator,
    /// CLI request ID -> JSON-RPC call ID for pending Flux/plugin MCP tool calls.
    pub(in crate::model::factory) tool_calls: HashMap<String, Value>,
    /// CLI request ID -> base hook response for pending PostToolUse LSP checks.
    pub(in crate::model::factory) edit_hooks: HashMap<String, Value>,
}
