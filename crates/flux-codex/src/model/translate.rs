//! Pure, stateful translator from Codex app-server v2 frames to protocol-agnostic
//! [`flux_agent::AgentEvent`]s.
//!
//! Handles streaming assistant text, optional reasoning summaries, plans, task lists, commands,
//! multi-file `fileChange` patches (with reverse-applied [`FileDiff`]s for rollback and the Commit
//! panel), generated images (`ToolCall::ImageGeneration` + `ToolResult.images`), MCP and dynamic
//! tool calls, nested subagent threads (`subAgentActivity` correlated by `agentThreadId`),
//! approvals (with `id: 0` support, `availableDecisions`, and separate turn-scoped permission
//! grants), interactive user questions, token usage, rate limits, and paginated history replay.
//!
//! [`FileDiff`]: flux_agent::FileDiff

/// The enums, one per file.
mod enums {
    pub(super) mod pending_codex_request;
    pub(super) mod request_action;
}
/// The structs, one per file.
mod structs {
    pub(super) mod codex_translator;
    pub(super) mod tracked_file_change;
    pub(super) mod turn_tracker;
}
/// The code: the methods of the types above (named as their files), the end of a turn, the
/// approval options, Codex's question about Flux's tools, the file change cards, the generated
/// images, the content of items, the labels of commands and the capped output text.
mod implementations {
    pub(super) mod approval_options;
    mod codex_translator;
    pub(super) mod command_labels;
    pub(super) mod command_writes;
    pub(super) mod file_cards;
    pub(super) mod file_change_descriptions;
    pub(super) mod generated_images;
    pub(super) mod item_content;
    pub(super) mod output_text;
    mod own_tools;
    mod pending_codex_request;
    pub(super) mod turn_endings;
    mod turn_tracker;
}

use enums::pending_codex_request::PendingCodexRequest;
pub use enums::request_action::RequestAction;
use implementations::approval_options::{
    build_command_options, describe_requested_permissions, pick_accept_decision,
};
use implementations::command_labels::{
    command_activity_label, display_command, reads_imagegen_skill, truncate_chars,
};
use implementations::file_change_descriptions::{describe_file_changes, summarize_file_changes};
use implementations::generated_images::{
    build_image_generation_call, decode_data_uri, extract_generated_images, sniff_image_media_type,
};
use implementations::item_content::{
    extract_dynamic_content, extract_mcp_content, extract_reasoning_text, format_inline_questions,
    parse_user_message_content, qualified_mcp_name,
};
use implementations::output_text::{append_capped, parse_retry_counts};
pub(crate) use implementations::turn_endings::history_turn_end;
use implementations::turn_endings::turn_finished;
pub use structs::codex_translator::CodexTranslator;
use structs::tracked_file_change::TrackedFileChange;
use structs::turn_tracker::TurnTracker;
