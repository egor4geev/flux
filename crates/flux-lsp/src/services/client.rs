//! A running language server: lifecycle, requests and responses, notifications, server events.
//!
//! Three background threads per server: a writer (our messages go to stdin in call order, so a
//! server that doesn't read never blocks the caller), a reader (responses resolve their futures,
//! notifications become [`ServerEvent`]s, server requests are answered right there — except
//! `workspace/applyEdit`, which the window answers through [`ApplyEdit`]), and a stderr reader. The process belongs to the [`LanguageServer`] handles: when the last one is dropped it
//! is killed. Set `FLUX_LSP_LOG=1` to log the traffic and the server's stderr to our stderr.
//!
//! Part 10.5: rust-analyzer's `experimental/serverStatus` (a project it couldn't load) is an event,
//! the server's stderr and messages go to its [`ServerLog`], and files it registers to watch
//! (`workspace/didChangeWatchedFiles`) are kept here: [`LanguageServer::files_changed`] sends it
//! the changes that match.

/// The enums, one per file.
mod enums {
    pub(super) mod phase;
    pub(super) mod request_error;
}
/// The structs, one per file.
mod structs {
    pub(super) mod apply_edit;
    pub(super) mod cancel_on_drop;
    pub(super) mod language_server;
    pub(super) mod process_guard;
    pub(super) mod reply;
    pub(super) mod server_status;
    pub(super) mod shared;
    pub(super) mod state;
}
/// Methods by type and free functions by purpose.
mod implementations {
    mod apply_edit;
    mod cancel_on_drop;
    pub(super) mod initialization;
    mod language_server;
    pub(super) mod log_text;
    pub(super) mod notifications;
    mod process_guard;
    mod reply;
    mod request_error;
    mod server_status;
    mod shared;
}

#[cfg(doc)]
use crate::{ServerEvent, ServerLog};
use enums::phase::Phase;
pub use enums::request_error::RequestError;
use implementations::initialization::initialize_params;
use implementations::log_text::abbreviate;
use implementations::log_text::truncate;
use implementations::notifications::notification;
use implementations::notifications::progress_event;
pub use structs::apply_edit::ApplyEdit;
use structs::cancel_on_drop::CancelOnDrop;
pub use structs::language_server::LanguageServer;
use structs::process_guard::ProcessGuard;
use structs::reply::Reply;
pub use structs::server_status::ServerStatus;
use structs::shared::Shared;
use structs::state::Callback;
use structs::state::State;
