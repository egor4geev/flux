//! What other domains ask: the generation, the language servers, the problems.

use std::path::Path;

use flux_dap::DebugAdapter;
use flux_lsp::config::ServerConfig;
use gpui::App;

use crate::model::contributions::Contributions;

/// Bumps on every change of the contributions: for those who keep what they derived from them and
/// compare it later (observers of the global are told anyway).
#[allow(dead_code)]
pub fn generation(cx: &App) -> u64 {
    cx.try_global::<Contributions>()
        .map_or(0, |contributions| contributions.generation)
}

/// The language servers of the turned-on plugins, in their order: for a file, the first one that
/// serves it is the main one.
pub fn servers(cx: &App) -> Vec<ServerConfig> {
    cx.try_global::<Contributions>()
        .map(|contributions| contributions.servers.clone())
        .unwrap_or_default()
}

/// The debug adapters of the turned-on plugins, in their order.
pub fn debug_adapters(cx: &App) -> Vec<DebugAdapter> {
    cx.try_global::<Contributions>()
        .map(|contributions| contributions.debug_adapters.clone())
        .unwrap_or_default()
}

/// The plugin that brings the language server `name` (its id).
pub fn server_plugin(name: &str, cx: &App) -> Option<String> {
    cx.try_global::<Contributions>()
        .and_then(|contributions| contributions.server_plugins.get(name).cloned())
}

/// The id language servers know a file's language by (`textDocument/didOpen`): the language's
/// `lsp-id`, or its id; "plaintext" for a file without a language.
pub fn lsp_language_id(path: &Path, cx: &App) -> String {
    let Some(language) = flux_syntax::language_for_path(path) else {
        return "plaintext".into();
    };
    cx.try_global::<Contributions>()
        .and_then(|contributions| contributions.lsp_ids.get(language.name()).cloned())
        .unwrap_or_else(|| language.name().to_string())
}

/// What went wrong reading a plugin's contributions (a missing query, a broken theme).
pub fn problems(plugin: &str, cx: &App) -> Vec<String> {
    cx.try_global::<Contributions>()
        .and_then(|contributions| contributions.problems.get(plugin).cloned())
        .unwrap_or_default()
}
