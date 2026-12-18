//! JSON-RPC 2.0 over stdio transport for an ACP agent subprocess.
//!
//! Runs on `std::thread` with `futures` channels (no async runtime, matching `flux-claude` and
//! `flux-lsp`). Preserves exact JSON `Value` IDs on agent→client requests because `agy acp` emits
//! string request IDs (`"1"`, `"2"`).

/// The enums, one per file.
mod enums {
    pub(super) mod process_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod acp_process;
    pub(super) mod rpc_error;
    pub(super) mod spawn_options;
}
/// The code: the methods and trait impls of the types above (named as their files), the reading
/// of the agent's messages, the thread sync, the spawn environment.
mod implementations {
    mod acp_process;
    pub(super) mod incoming_messages;
    mod rpc_error;
    pub(super) mod spawn_environment;
    pub(super) mod thread_sync;
}

pub use enums::process_event::ProcessEvent;
use implementations::incoming_messages::{dispatch_incoming, lossy_lines};
use implementations::spawn_environment::is_proxy_key;
pub(crate) use implementations::spawn_environment::safe_cwd;
pub(crate) use implementations::thread_sync::{lock, recv_with_timeout};
pub use structs::acp_process::AcpProcess;
use structs::acp_process::PendingMap;
pub use structs::rpc_error::RpcError;
pub use structs::spawn_options::SpawnOptions;
