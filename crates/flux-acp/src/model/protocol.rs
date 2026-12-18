//! Tolerant ACP v1 JSON-RPC message builders and response parsers.
//!
//! Verified against live `agy 1.5.20` recordings (`PROTOCOL.md`). Unknown fields and draft
//! extensions never fail parsing.

/// The structs, one per file.
mod structs {
    pub(super) mod initialize_result;
    pub(super) mod listed_session;
    pub(super) mod parsed_config;
    pub(super) mod prompt_result;
    pub(super) mod session_result;
}
/// The code: the request builders, the response parsers, the modes and efforts.
mod implementations {
    pub(super) mod modes_and_efforts;
    pub(super) mod request_builders;
    pub(super) mod response_parsers;
}

pub use flux_agent::mcp_bridge::McpServerEntry;
pub use implementations::modes_and_efforts::{
    BYPASS_PERMISSIONS_MODE_ID, bypass_permissions_mode, gemini_default_efforts,
    gemini_default_modes, mode_role_from_id,
};
pub use implementations::request_builders::{
    elicitation_accept_response, elicitation_decline_response, initialize_params,
    permission_cancelled_response, permission_selected_response, prompt_params,
    session_cancel_params, session_close_params, session_list_params, session_load_params,
    session_new_params, session_resume_params, set_config_option_params,
};
pub use implementations::response_parsers::{
    filter_sessions_for_cwd, group_models_from_ids, parse_available_commands, parse_initialize,
    parse_permission_options, parse_prompt_result, parse_session_config, parse_session_list,
    parse_session_result,
};
pub use structs::initialize_result::InitializeResult;
pub use structs::listed_session::ListedSession;
pub use structs::parsed_config::ParsedConfig;
pub use structs::prompt_result::PromptResult;
pub use structs::session_result::SessionResult;
