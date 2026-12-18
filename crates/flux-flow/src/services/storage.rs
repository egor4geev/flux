//! Persistent storage for `flux-flow` (ADR-042, ADR-045):
//!
//! - `<dir>/flows/<flow_id>.json`: declarative workflow graphs (atomic write via temp + rename).
//! - `<dir>/project-groups.json`: project groups and routing rules.
//! - `<dir>/flow-runs.jsonl`: sanitized run history (14-day retention, <= 200-char summaries,
//!   never containing chat or comment bodies).
//! - `<dir>/flow-state.bin` (+ `flow-state.key`, `flow-state.lock`): ChaCha20-Poly1305 encrypted
//!   vault holding approval drafts, paused event queue, offline digest, dedup IDs, cooldown/streak
//!   counters, and kill-switch state. Uses the same security model as `flux_plugin::secrets`
//!   (ADR-042): random 96-bit nonce per write, header as AAD, 0600 unix permissions, DPAPI on
//!   Windows, `file.lock()`, atomic rename, and `.unreadable-<unix>` side-stepping on corruption.

/// The enums, one per file.
mod enums {
    pub(super) mod approval_resume_point;
    pub(super) mod unreadable;
}
/// The structs, one per file.
mod structs {
    pub(super) mod flow_storage;
    pub(super) mod in_flight_run;
    pub(super) mod pending_approval;
    pub(super) mod persisted_flow_state;
}
/// The code: the methods of the storage (named as its file), private files written atomically and
/// the vault's key.
mod implementations {
    pub(super) mod flow_storage;
    pub(super) mod private_files;
    pub(super) mod vault_key;
}

pub use enums::approval_resume_point::ApprovalResumePoint;
use enums::unreadable::Unreadable;
pub use implementations::flow_storage::RUN_LOG_RETENTION_SECS;
use implementations::private_files::{ensure_private_dir, private_open_options, write_atomic};
use implementations::vault_key::{KEY_LEN, Key, cipher, key_file};
pub use structs::flow_storage::FlowStorage;
pub use structs::in_flight_run::InFlightRun;
pub use structs::pending_approval::PendingApproval;
pub use structs::persisted_flow_state::PersistedFlowState;
