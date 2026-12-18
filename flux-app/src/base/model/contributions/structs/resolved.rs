use std::collections::HashMap;

use flux_lsp::config::ServerConfig;
use flux_syntax::LanguageConfig;

/// What the turned-on plugins add, read from their files: nothing is put in place yet.
#[derive(Default)]
pub(crate) struct Resolved {
    /// The languages of each plugin, in the plugins' order (a plugin without languages too: its
    /// earlier ones go).
    pub(crate) languages: Vec<(String, Vec<LanguageConfig>)>,
    pub(crate) servers: Vec<ServerConfig>,
    pub(crate) server_plugins: HashMap<String, String>,
    pub(crate) lsp_ids: HashMap<String, String>,
    /// (plugin id, what went wrong).
    pub(crate) problems: Vec<(String, String)>,
}
