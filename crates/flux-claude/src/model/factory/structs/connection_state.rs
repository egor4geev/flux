use std::collections::HashMap;
use std::time::Instant;

use serde_json::Value;

use crate::translate::ClaudeTranslator;

#[derive(Default)]
pub(in crate::model::factory) struct ConnectionState {
    /// The CLI answered `initialize`: messages go to it at once.
    pub(in crate::model::factory) initialized: bool,
    /// Stop was pressed before that: the turn is over once the answer comes. Without one the
    /// process is as stuck as in any other turn, and the session ends it.
    pub(in crate::model::factory) stopped: bool,
    /// Messages written before that, with their ids. A Stop drops them.
    pub(in crate::model::factory) waiting: Vec<(String, flux_agent::UserInput)>,
    pub(in crate::model::factory) translator: ClaudeTranslator,
    /// CLI request ID -> JSON-RPC call ID for pending Flux/plugin MCP tool calls.
    pub(in crate::model::factory) tool_calls: HashMap<String, Value>,
    /// CLI request ID -> base hook response for pending PostToolUse LSP checks.
    pub(in crate::model::factory) edit_hooks: HashMap<String, Value>,
    /// When `get_usage` was last requested on this connection (post-turn cooldown).
    pub(in crate::model::factory) last_limits_fetch: Option<Instant>,
    /// When an `AgentEvent::LimitsUpdated` last arrived on this connection.
    pub(in crate::model::factory) last_limits_event: Option<Instant>,
}
