//! [`flux_agent::AgentFactory`] and [`flux_agent::AgentConnection`] implementation for ChatGPT
//! over OpenAI Codex CLI (`codex app-server --stdio`).

/// The enums, one per file.
mod enums {
    pub(super) mod queued_command;
}
/// The structs, one per file.
mod structs {
    pub(super) mod codex_connection;
    pub(super) mod codex_factory;
    pub(super) mod connection_state;
    pub(super) mod session_policy;
}
/// The code: the methods and trait impls of the types above (named as their files), the session
/// handshake, the dispatch of a live session's commands and the modes applied to the translator.
mod implementations {
    mod codex_connection;
    pub(super) mod codex_factory;
    pub(super) mod session_dispatch;
    pub(super) mod session_handshake;
    pub(super) mod session_policy;
    pub(super) mod translator_modes;
    pub(super) mod turn_dispatch;
}

use enums::queued_command::QueuedCommand;
pub use implementations::codex_factory::CHATGPT_AGENT_ID;
use implementations::codex_factory::RPC_TIMEOUT;
use implementations::session_dispatch::{
    dispatch_rename, handle_server_request, prompt_title, spawn_limits_fetch,
};
use implementations::session_handshake::{
    fetch_all_models, fetch_skills, rpc_to_agent_error, run_handshake, run_initialize,
    thread_read_error,
};
use implementations::session_policy::SANDBOX_HOLDS;
use implementations::translator_modes::apply_mode_to_translator;
use implementations::turn_dispatch::{dispatch_send, interrupt_turn, report_stopped};
use structs::codex_connection::CodexConnection;
pub use structs::codex_factory::CodexFactory;
use structs::connection_state::ConnectionState;
use structs::session_policy::SessionPolicy;
