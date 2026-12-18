//! Line-delimited JSON-RPC transport over stdio for `codex app-server --stdio`.
//!
//! Runs on `std::thread` with `futures` channels (no async runtime, per ADR-019 and ADR-046).
//! Outbound frames omit `"jsonrpc"` and `Content-Length` headers, matching the observed wire
//! contract (`PROTOCOL.md`). Server requests are distinguished from responses by the presence of
//! `"method"`, and exact JSON request IDs (including `0`) are preserved verbatim.

/// The enums, one per file.
mod enums {
    pub(super) mod process_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod app_server_process;
    pub(super) mod rpc_error;
    pub(super) mod spawn_options;
}
/// The code: the methods and trait impls of the types above (named as their files), the live
/// app-servers ended on quit, the reading of their messages, the lock and receive helpers, the
/// spawn environment.
mod implementations {
    mod app_server_process;
    pub(super) mod incoming_messages;
    pub(super) mod live_processes;
    mod rpc_error;
    pub(super) mod spawn_environment;
    pub(super) mod thread_sync;
}

pub use enums::process_event::ProcessEvent;
use implementations::incoming_messages::{dispatch_incoming, lossy_lines};
use implementations::live_processes::LIVE;
pub use implementations::live_processes::end_all;
pub(crate) use implementations::spawn_environment::safe_cwd;
pub(crate) use implementations::thread_sync::lock;
use implementations::thread_sync::recv_with_timeout;
pub use structs::app_server_process::AppServerProcess;
use structs::app_server_process::PendingMap;
pub use structs::rpc_error::RpcError;
pub use structs::spawn_options::SpawnOptions;
