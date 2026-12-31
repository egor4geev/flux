//! What the turned-on plugins add without code (stage 8.3, ADR-032): languages — their grammars,
//! highlighting and injections queries and file patterns go to flux-syntax's registry; language
//! servers — the window's language servers ([`servers`]); debug adapters — the window's debugger
//! ([`debug_adapters`]); color themes — [`crate::theme`]; sets of file icons and the languages' own
//! file icons — [`crate::icon_themes`].
//!
//! The plugin store calls [`refresh`] with its turned-on plugins whenever they change (a plugin
//! turned on or off, installed, removed, reloaded); [`init`] does the same before the window opens,
//! so the first frame already has the chosen theme and icons. A refresh that changes nothing is
//! cheap: the plugins' entries are compared first.

/// The structs, one per file.
mod structs {
    pub(super) mod contributions;
    pub(super) mod resolved;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod contribution_queries;
    pub(super) mod contribution_refresh;
    pub(super) mod contributions;
    pub(super) mod language_configs;
}

pub use implementations::contribution_queries::debug_adapters;
pub use implementations::contribution_queries::lsp_language_id;
pub use implementations::contribution_queries::problems;
pub use implementations::contribution_queries::server_plugin;
pub use implementations::contribution_queries::servers;
pub use implementations::contribution_refresh::init;
pub use implementations::contribution_refresh::refresh;
pub use implementations::contribution_refresh::resolve;
pub use structs::contributions::Contributions;
pub use structs::resolved::Resolved;

use implementations::language_configs::{debug_adapter, language_config, server_config};
