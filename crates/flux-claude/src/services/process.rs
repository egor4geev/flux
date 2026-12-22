//! One `claude` process in host mode: JSON lines over stdin and stdout on background threads (no
//! async runtime, as flux-lsp — ADR-019). Frames come out of a `futures` channel the window's UI
//! task awaits; Flux's control requests get their answers through one-shot channels.
//!
//! `FLUX_CLAUDE_LOG=1` prints every line in both directions and the CLI's stderr to Flux's stderr.

/// The enums, one per file.
mod enums {
    pub(super) mod process_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod claude_process;
}
/// The code: the methods of the process (named as its file) and the free functions by purpose.
mod implementations {
    pub(super) mod claude_process;
    pub(super) mod message_ids;
    pub(super) mod pipe_threads;
    pub(super) mod state_lock;
}

pub use enums::process_event::ProcessEvent;
use implementations::claude_process::EXIT_GRACE;
pub use implementations::message_ids::new_uuid;
use implementations::pipe_threads::{spawn_reader, spawn_stderr, spawn_writer};
use implementations::state_lock::lock;
pub use structs::claude_process::Process;
use structs::claude_process::Waiters;
