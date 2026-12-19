//! Files changed outside Flux go to the language servers (part 10.5): the servers register what
//! they watch (`client/registerCapability` with `workspace/didChangeWatchedFiles` and glob
//! patterns), the window's watcher feeds the matching changes to them.
//!
//! A watcher (FSEvents, [`flux_fs::watch::Watcher`]) runs for each workspace root of a server that
//! watches files, only while one does. Its events are coalesced for [`COALESCE`], then — off the
//! UI thread — the paths no server watches are dropped, the rest are told apart: gone — Deleted;
//! born a moment ago (the file's creation time) — Created; otherwise Changed. A server gets the
//! changes it watches in one notification ([`flux_lsp::LanguageServer::files_changed`]); a
//! `cargo build` that writes thousands of files under `target/` costs a few batches, and only
//! what matches the globs (rust-analyzer's `**/*.rs`) is sent.
//!
//! [`COALESCE`]: crate::editor::services::lsp::watch::implementations::file_events::COALESCE

/// The structs, one per file.
mod structs {
    pub(super) mod watch_state;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod file_events;
    pub(super) mod watch_state;
}

pub(crate) use structs::watch_state::WatchState;

use implementations::file_events::{forward, outermost};
