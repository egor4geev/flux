//! Claude Code implementation of [`flux_agent::AgentFactory`] and [`flux_agent::AgentConnection`].
//!
//! Drives the user's `claude` CLI in host mode (`stream-json` + control protocol, ADR-030) and
//! translates its frames, hooks, and in-process MCP server into protocol-agnostic [`AgentEvent`]s.
//!
//! [`AgentEvent`]: flux_agent::AgentEvent

/// The structs, one per file.
mod structs {
    pub(super) mod claude_connection;
    pub(super) mod claude_factory;
    pub(super) mod connection_state;
}
/// The code: the trait impls of the types above (named as their files) and the free functions by purpose.
mod implementations {
    mod claude_connection;
    pub(super) mod claude_factory;
    pub(super) mod control_requests;
    pub(super) mod launch_environment;
    pub(super) mod state_lock;
    pub(super) mod usage_refresh;
}

pub use implementations::claude_factory::AGENT_ID;
use implementations::control_requests::{
    handle_cli_request, recv_with_deadline, send_fire_and_forget,
};
use implementations::launch_environment::{proxy_env, system_prompt_file};
use implementations::state_lock::lock;
use implementations::usage_refresh::{
    USAGE_RETRY_BACKOFF, fetch_initial_usage, note_limits_event, spawn_post_turn_usage_fetch,
    spawn_usage_fetch,
};
pub use structs::claude_connection::ClaudeConnection;
pub use structs::claude_factory::ClaudeFactory;
use structs::connection_state::ConnectionState;
