use std::collections::{HashMap, HashSet};
use std::time::Instant;

use crate::model::protocol::ParsedConfig;
use crate::model::translate::{PendingElicitation, PendingPermission};

/// Stateful translator for one ACP session.
#[derive(Debug, Default)]
pub struct AcpTranslator {
    /// Tool call IDs already emitted via `AgentEvent::ToolStart`.
    pub(in crate::model::translate) seen_tools: HashSet<String>,
    /// Unwrapped qualified MCP tool names (`mcp_flux_<tool>`, `mcp__<server>__<tool>`) remembered
    /// per `toolCallId` for lazy `call_mcp_tool` wrappers whose later updates may omit `rawInput`.
    pub(in crate::model::translate) unwrapped_mcp_names: HashMap<String, String>,
    /// Read-only Flux MCP tool names (bare names without `mcp_flux_` prefix) that should be
    /// auto-approved on `session/request_permission`.
    pub(in crate::model::translate) read_only_flux_tools: HashSet<String>,
    /// Full-autopilot bypass mode: auto-approve tool and edit permission requests without asking.
    pub(in crate::model::translate) bypass_permissions: bool,
    /// Active pending `session/request_permission` requests keyed by synthetic request ID.
    pub(in crate::model::translate) permissions: HashMap<String, PendingPermission>,
    /// Active pending `elicitation/create` requests keyed by synthetic request ID.
    pub(in crate::model::translate) elicitations: HashMap<String, PendingElicitation>,
    /// In-flight `session/prompt` request IDs (supports mid-turn steering where prompt #2 closes
    /// prompt #1 early without `usage`).
    pub(in crate::model::translate) active_prompts: Vec<(u64, Instant)>,
    /// Cached model list from `session/new|load|resume` so `config_option_update` preserves
    /// per-model effort matrices.
    pub(in crate::model::translate) last_config: ParsedConfig,
    /// Monotonic counter for synthetic request IDs when needed.
    pub(in crate::model::translate) next_req: u64,
}
