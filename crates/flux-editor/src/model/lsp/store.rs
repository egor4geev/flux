//! Language servers of a window: one per server config and workspace root, started when the first
//! document it serves is opened. Keeps each editor's document open on its server (`didOpen`,
//! `didChange`, `didSave`, `didClose`), routes diagnostics to editors, and reports server status for
//! the status bar. Features (completion, hover, navigation) ask [`document_server`] for the server.
//!
//! The workspace root of a server is the project root; without one (files opened from the start
//! screen), the repository of the file, otherwise its directory. Documents outside the project
//! root (a dependency reached by go to definition) stay on the project's server: servers know
//! their dependencies, and a second rust-analyzer per dependency would be heavy.
//!
//! A server that is not on the machine is installed by Flux, if it knows how (`flux_lsp::install`:
//! npm packages with their own Node.js, GitHub releases, `go install`), with the progress in the
//! status bar; one it can't install says why, quietly. One that exits, or fails to install, is
//! shown in the status bar and is started again by the next document it serves, a click on the
//! status, or the "Restart" command.
//!
//! A document may have several servers (Python: pyright for the language, ruff for formatting and
//! linting): it is open on all of them, the first is the main one (completion, hover, navigation),
//! diagnostics are kept per server. Plugin API 0.4: a `secondary` server (ESLint, Tailwind CSS) is
//! never the main one while there is another, its completion and hover join the main server's
//! ([`merged_servers`]); one with an `activation` starts only in projects with its config files or
//! npm dependencies ([`LspStore::disk_changed`] looks again). A server with `diagnosticProvider` is
//! asked for its problems (pull diagnostics, LSP 3.17) after a document opens and after edits;
//! they stand next to those it publishes by itself.
//!
//! Stage 8.3: the servers come from the language plugins (`[[language-servers]]`,
//! [`flux_base::contributions::servers`]). When the turned-on plugins change, so do the servers: one
//! whose config is gone stops, one whose config changed starts again, and documents that now have a
//! server (a language plugin was installed) are opened on it.
//!
//! Part 10.5: the user's settings of a server (`lsp.<server>` in `settings.json`) go over the
//! plugin's ([`crate::lsp::settings::configs`]); when they change, a running server takes new
//! `settings` without a restart (`workspace/didChangeConfiguration`), anything else starts it
//! again, and a server the user turned off stops.
//!
//! Part 9.2: a file nobody opened can be opened on its servers without an editor — a background
//! document (Flux's tools for Claude: the problems of a file, its definitions and usages); a few are
//! kept, the least recently used closed. What servers published last is kept as they sent it (the
//! context of ⌥↵ code actions carries a problem's `data`), and a caller can wait for the next
//! publication of a file. A server's `workspace/applyEdit` goes to the window
//! ([`LspEvent::ApplyEdit`]).
//!
//! Part 10.5: a project the server couldn't load (rust-analyzer's `experimental/serverStatus`)
//! shows in the status bar and as a notification once it settles, with Restart, Configure… and
//! Show Log; a click on the status opens the window's servers ([`crate::lsp::status`]), where a
//! server can also be stopped (it stays stopped until started there). Files the servers watch get
//! the changes on disk ([`crate::lsp::watch`]).

/// The enums, one per file.
mod enums {
    pub(super) mod status;
    pub(super) mod tone;
}
/// The structs, one per file.
mod structs {
    pub(super) mod background_document;
    pub(super) mod file_report;
    pub(super) mod lsp_document;
    pub(super) mod lsp_store;
    pub(super) mod progress;
    pub(super) mod pull;
    pub(super) mod server;
    pub(super) mod server_key;
    pub(super) mod server_summary;
    pub(super) mod status_line;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod document_changes;
    pub(super) mod documents;
    mod file_report;
    mod lsp_accessors;
    pub(super) mod lsp_store;
    mod reports;
    pub(super) mod server;
    mod server_key;
    pub(super) mod server_launch;
    pub(super) mod status;
    pub(super) mod status_bar_item;
    mod status_line;
    pub(super) mod store_setup;
}

pub use enums::tone::Tone;
pub use implementations::document_changes::path_changed;
pub use implementations::document_changes::saved;
pub use implementations::document_changes::schedule_pull;
pub use implementations::document_changes::text_changed;
pub use implementations::documents::MERGE_DEADLINE;
pub use implementations::documents::document_server;
pub use implementations::documents::document_server_with;
pub use implementations::documents::document_version;
pub use implementations::documents::merged_servers;
pub use implementations::status_bar_item::install_reason;
pub use implementations::store_setup::Restart;
pub use implementations::store_setup::RestartStopped;
pub use implementations::store_setup::init;
pub use structs::lsp_document::LspDocument;
pub use structs::lsp_store::LspStore;
pub use structs::server_key::ServerKey;
pub use structs::status_line::StatusLine;

use enums::status::Status;
use implementations::documents::{close_documents, open_background_documents, open_document};
use implementations::lsp_store::ActivationKey;
use implementations::server_launch::{install_server, is_not_found, launch};
use implementations::status_bar_item::status_line;
use structs::background_document::BackgroundDocument;
use structs::file_report::FileReport;
use structs::progress::Progress;
use structs::pull::Pull;
use structs::server::Server;
use structs::server_summary::ServerSummary;

pub use crate::api::{DiagnosticsChanged, FileServers, LspEvent};
