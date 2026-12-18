//! Generic ACP v1 [`flux_agent::AgentFactory`] + [`flux_agent::AgentConnection`] and the built-in
//! Google Gemini (`agy acp`) profile.

/// The enums, one per file.
mod enums {
    pub(super) mod queued_command;
}
/// The structs, one per file.
mod structs {
    pub(super) mod acp_connection;
    pub(super) mod acp_factory;
    pub(super) mod acp_profile;
    pub(super) mod connection_state;
}
/// The code: the methods and trait impls of the types above (named as their files), the session
/// handshake and the dispatch of a live session's commands.
mod implementations {
    mod acp_connection;
    pub(super) mod acp_factory;
    pub(super) mod acp_profile;
    pub(super) mod session_dispatch;
    pub(super) mod session_handshake;
}

use enums::queued_command::QueuedCommand;
use implementations::acp_factory::{INIT_TIMEOUT, LOAD_TIMEOUT, RPC_TIMEOUT};
pub use implementations::acp_profile::GEMINI_AGENT_ID;
use implementations::session_dispatch::{
    dispatch_config_option, dispatch_prompt, handle_agent_request, spawn_limits_fetch,
};
use implementations::session_handshake::run_handshake;
use structs::acp_connection::AcpConnection;
pub use structs::acp_factory::AcpFactory;
pub use structs::acp_profile::AcpProfile;
use structs::connection_state::ConnectionState;
