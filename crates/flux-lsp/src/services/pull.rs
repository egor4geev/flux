//! Pull diagnostics (LSP 3.17, `textDocument/diagnostic`): a server that has `diagnosticProvider`
//! is asked for a document's problems instead of publishing them (ESLint's server publishes none).
//! The client keeps each document's last `resultId`: with it the server may answer "unchanged".

/// The structs, one per file.
mod structs {
    pub(super) mod pulled;
}
/// Methods by type and free functions by purpose.
mod implementations {
    pub(super) mod capabilities;
    mod pulled;
}

pub use crate::api::PulledReport;
pub use implementations::capabilities::provider;
pub use structs::pulled::Pulled;
