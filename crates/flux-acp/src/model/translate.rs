//! Pure, I/O-light translator from ACP v1 frames to protocol-agnostic [`flux_agent::AgentEvent`]s.
//!
//! Handles streaming text and thinking, tool calls & full-file diffs (filtering out agent-private
//! artifact writes), task lists (`update_steps` and standard ACP `plan`), interactive permissions
//! (with auto-approval for read-only Flux MCP tools), interactive form elicitations (`ask_question`
//! single- and multi-select plus free-form Other), and `session/load` history replay.

/// The enums, one per file.
mod enums {
    pub(super) mod request_action;
}
/// The structs, one per file.
mod structs {
    pub(super) mod acp_translator;
    pub(super) mod elicitation_field;
    pub(super) mod pending_elicitation;
    pub(super) mod pending_permission;
}
/// The code: the methods of the translator (named as its file), the classification of tool
/// calls, the elicitation forms and the choice of permission options.
mod implementations {
    mod acp_translator;
    pub(super) mod elicitation_forms;
    pub(super) mod permission_options;
    pub(super) mod tool_classification;
}

pub use enums::request_action::RequestAction;
use implementations::elicitation_forms::{encode_elicitation_answers, parse_elicitation_form};
use implementations::permission_options::{pick_allow_option, pick_reject_option};
pub use implementations::tool_classification::is_artifact_write;
use implementations::tool_classification::{
    activity_label_for, classify_tool_call, extract_permission_edit, extract_text_content,
    extract_tool_result, map_tool_state, parse_update_steps, permission_description,
    permission_display_name, tool_input, tool_name, unwrap_lazy_mcp,
};
pub use structs::acp_translator::AcpTranslator;
pub use structs::elicitation_field::ElicitationField;
pub use structs::pending_elicitation::PendingElicitation;
pub use structs::pending_permission::PendingPermission;
