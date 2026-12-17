//! OpenAI Codex CLI (`codex app-server --stdio`) integration for Flux (no UI).
//!
//! Implements [`flux_agent::AgentFactory`] and [`flux_agent::AgentConnection`] via [`CodexFactory`]
//! over Codex's native line-delimited JSON-RPC stdio protocol (`PROTOCOL.md`, ADR-046).

pub mod cli;
pub mod diff;
pub mod factory;
pub mod private;
pub mod process;
pub mod protocol;
pub mod translate;
pub mod worktree;

pub use cli::{CODEX_PATH_ENV, CodexCli};
pub use factory::{CHATGPT_AGENT_ID, CodexFactory};
pub use process::{
    AppServerProcess, ProcessEvent, RpcError, SpawnOptions, end_all as end_all_processes,
};
pub use translate::{CodexTranslator, RequestAction};
