//! Stdio-to-local-IPC MCP bridge for coding agents.
//!
//! ACP servers such as `agy acp` spawn MCP servers configured in `session/new.mcpServers` as stdio
//! subprocesses. Flux registers itself (`flux --mcp-bridge <endpoint>`) as the `"flux"` stdio MCP
//! server; the bridge process connects back to [`McpBridgeServer`] inside the live Flux session
//! and relays newline-delimited JSON-RPC frames bidirectionally.
//!
//! - On Unix (macOS / Linux): binds a private `0600` Unix domain socket in `temp_dir` (no firewall
//!   prompt, no TCP port). If the environment's sandbox blocks `AF_UNIX` connections, falls back
//!   automatically to a private `0600` named-pipe (FIFO) pair (`fifo://<dir>`) so subprocess IPC
//!   still works end-to-end.
//! - On Windows: binds a `127.0.0.1:0` TCP loopback listener authenticated with a random
//!   per-session hex token passed in `FLUX_MCP_TOKEN`.

/// The enums, one per file.
mod enums {
    #[cfg(unix)]
    pub(super) mod unix_cleanup;
}
/// The structs, one per file.
mod structs {
    pub(super) mod mcp_bridge_server;
    pub(super) mod mcp_server_entry;
    pub(super) mod pending_call;
}
/// The code: the methods of the types above (named as their files), the bridge's listeners and
/// connections in Flux, and the stdio relay of the bridge process.
mod implementations {
    pub(super) mod bridge_connections;
    pub(super) mod mcp_bridge_server;
    mod mcp_server_entry;
    pub(super) mod stdio_relay;
}

#[cfg(unix)]
use enums::unix_cleanup::UnixCleanup;
#[cfg(not(unix))]
use implementations::bridge_connections::start_tcp;
#[cfg(unix)]
use implementations::bridge_connections::start_unix;
use implementations::bridge_connections::{generate_token, lock, write_json_line};
pub use implementations::mcp_bridge_server::{MCP_BRIDGE_FLAG, MCP_BRIDGE_TOKEN_ENV};
pub use implementations::stdio_relay::run_stdio_bridge;
pub use structs::mcp_bridge_server::McpBridgeServer;
pub use structs::mcp_server_entry::McpServerEntry;
use structs::pending_call::PendingCall;
