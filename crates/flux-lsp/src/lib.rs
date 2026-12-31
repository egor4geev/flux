//! Language Server Protocol client without UI.
//!
//! Starts language servers as child processes and talks JSON-RPC to them over stdio on background
//! threads; responses and server events come out as `futures` types, so any executor (gpui in
//! flux-app) can await them. Positions on our side are character indices in a [`Rope`], as
//! everywhere in flux; on the wire they are UTF-16 (the only encoding we advertise).
//!
//! [`Rope`]: flux_core::Rope

/// Contracts shared with the editor and language plugins.
mod api;
/// Positions, edits, snippets, merging and server output.
mod model {
    pub mod edit;
    pub mod merge;
    pub mod output;
    pub mod position;
    pub mod snippet;
}
/// Server configuration, installation, processes and communication.
mod services {
    pub(super) mod client;
    pub mod config;
    #[cfg(test)]
    pub(crate) mod fixtures;
    pub mod install;
    pub mod pull;
    pub mod sync;
    pub(super) mod transport;
    mod watch;
}

pub use api::{Health, Install, ServerEvent};
pub use lsp_types;
pub use model::output::{LogSource, ServerLog};
pub use model::position::Lines;
pub use model::{edit, merge, output, position, snippet};
pub use services::client::{ApplyEdit, LanguageServer, RequestError, ServerStatus};
pub use services::config::{Activation, ServerConfig, server_for_path, servers_for_path};
#[cfg(test)]
pub(crate) use services::fixtures;
// The debug adapters' protocol has the same frames.
pub use services::transport::{frame, read_message};
pub use services::{config, install, pull, sync};
