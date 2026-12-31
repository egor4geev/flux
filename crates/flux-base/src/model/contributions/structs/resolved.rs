use std::collections::HashMap;

use flux_dap::DebugAdapter;
use flux_lsp::config::ServerConfig;
use flux_syntax::LanguageConfig;

/// What the turned-on plugins add, read from their files: nothing is put in place yet.
#[derive(Default)]
pub struct Resolved {
    /// The languages of each plugin, in the plugins' order (a plugin without languages too: its
    /// earlier ones go).
    pub languages: Vec<(String, Vec<LanguageConfig>)>,
    pub servers: Vec<ServerConfig>,
    pub debug_adapters: Vec<DebugAdapter>,
    pub server_plugins: HashMap<String, String>,
    pub lsp_ids: HashMap<String, String>,
    /// (plugin id, what went wrong).
    pub problems: Vec<(String, String)>,
}
