//! Tolerant Codex app-server v2 JSON-RPC builders and response parsers.
//!
//! Verified against Codex CLI 0.178.0 schemas and captured traces (`PROTOCOL.md`). Unknown fields
//! and optional extensions never fail parsing.

/// The structs, one per file.
mod structs {
    pub(super) mod account_info;
    pub(super) mod initialize_result;
    pub(super) mod listed_thread;
    pub(super) mod model_list_page;
    pub(super) mod thread_config_params;
    pub(super) mod thread_list_page;
    pub(super) mod thread_metadata;
}
/// The code: the methods of the account (named as its file), the request builders, the response
/// parsers, the modes and efforts.
mod implementations {
    mod account_info;
    pub(super) mod modes_and_efforts;
    pub(super) mod request_builders;
    pub(super) mod response_parsers;
}

pub use implementations::modes_and_efforts::{
    BYPASS_PERMISSIONS_MODE_ID, codex_default_efforts, codex_default_modes,
    collect_efforts_from_models, format_effort_name, mode_role_from_id,
};
pub use implementations::request_builders::{
    account_read_params, encode_user_input, ephemeral_ask_thread_start_params, initialize_params,
    model_list_params, rate_limits_read_params, sandbox_policy_json, skills_list_params,
    thread_delete_params, thread_items_list_params, thread_list_params, thread_name_set_params,
    thread_read_params, thread_resume_params, thread_start_params, thread_turns_list_params,
    thread_unsubscribe_params, turn_interrupt_params, turn_start_params, turn_steer_params,
};
pub(crate) use implementations::response_parsers::unix_ms_to_system_time;
pub use implementations::response_parsers::{
    default_auth_methods, filter_threads_for_cwd, format_plan_type, parse_account,
    parse_initialize, parse_model_list, parse_rate_limits, parse_skills_list, parse_thread_list,
    parse_thread_metadata,
};
pub use structs::account_info::AccountInfo;
pub use structs::initialize_result::InitializeResult;
pub use structs::listed_thread::ListedThread;
pub use structs::model_list_page::ModelListPage;
pub use structs::thread_config_params::ThreadConfigParams;
pub use structs::thread_list_page::ThreadListPage;
pub use structs::thread_metadata::ThreadMetadata;
