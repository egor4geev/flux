//! Pure, I/O-free translator from Claude Code host-mode wire frames ([`crate::protocol`]) to
//! protocol-agnostic [`flux_agent::AgentEvent`]s, plus Claude's control-response builders.

/// The enums, one per file.
mod enums {
    pub(super) mod stream_slot;
}
/// The structs, one per file.
mod structs {
    pub(super) mod claude_translator;
}
/// The code: the methods of the translator (named as its file) and the free functions by purpose.
mod implementations {
    mod claude_translator;
    pub(super) mod control_responses;
    pub(super) mod host_initialization;
    pub(super) mod partial_json;
    pub(super) mod task_events;
    pub(super) mod tool_call_parsing;
}

use enums::stream_slot::StreamSlot;
use implementations::control_responses::modified_edit_note;
pub use implementations::control_responses::{edited_path, permission_response};
pub use implementations::host_initialization::{
    EDIT_HOOK, EDIT_HOOK_TIMEOUT, TOOLS_HOOK, initialize_request,
};
pub use implementations::partial_json::parse_partial_json;
use implementations::task_events::{task_event_from_call, translate_task_event};
use implementations::tool_call_parsing::parse_todos;
pub use implementations::tool_call_parsing::{parse_questions, parse_tool_call};
pub use structs::claude_translator::ClaudeTranslator;
