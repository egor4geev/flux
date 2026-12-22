//! Agent Client Protocol (ACP v1) client and Google Gemini (`agy acp`) factory for Flux.
//!
//! Protocol reference verified against live recordings of `agy 1.5.20`: `PROTOCOL.md` next to this
//! crate.
//!
//! - [`cli`]: CLI discovery, proxy environment application, `--version`, `models`, conversation
//!   deletion.
//! - [`process`]: JSON-RPC 2.0 stdio transport on `std::thread` (no async runtime).
//! - [`protocol`]: tolerant ACP v1 request builders and response parsers.
//! - [`translate`]: pure stateful translator from ACP updates/requests to [`flux_agent::AgentEvent`].
//! - [`mcp_bridge`]: stdio-to-local-IPC MCP bridge (`flux --mcp-bridge <endpoint>`).
//! - [`usage`]: subscription quota retrieval via `agy -p /usage --output-format json`.
//! - [`factory`]: generic [`AcpFactory`] and built-in [`AcpProfile::gemini`].

/// Data and decisions without I/O: the ACP protocol, the translator, the factory, usage parsing.
mod model {
    pub mod factory;
    pub mod protocol;
    pub mod translate;
    pub mod usage;
}
/// The outside world: the `agy` CLI, the JSON-RPC stdio process, the factory’s ACP exchanges
/// and the subscription quota command.
mod services {
    pub mod cli;
    pub(crate) mod factory;
    pub mod process;
    pub(crate) mod usage;
}

pub use flux_agent::mcp_bridge;
pub use model::{factory, protocol, translate, usage};
pub use services::{cli, process};

pub use cli::AGY_PATH_ENV;
pub use factory::{AcpFactory, AcpProfile, GEMINI_AGENT_ID};
pub use mcp_bridge::{MCP_BRIDGE_FLAG, MCP_BRIDGE_TOKEN_ENV, run_stdio_bridge};
