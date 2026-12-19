//! Installing a language server off the UI thread.

use std::sync::atomic::AtomicBool;

use flux_lsp::config::ServerConfig;
use flux_lsp::install;
use futures::channel::mpsc::UnboundedSender;

/// Installs the server of `config`, each step of the installer's progress sent to `sender`; runs
/// in the background task of `install_server`.
pub(in crate::editor) fn install_with_progress(
    config: &ServerConfig,
    sender: UnboundedSender<install::Progress>,
    cancel: &AtomicBool,
) -> Result<(), String> {
    let progress = move |progress: install::Progress| {
        sender.unbounded_send(progress).ok();
    };
    install::install(config, &progress, cancel)
}
