//! Starting a server, installing it first when it is not on the machine.

use std::io;
use std::path::Path;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;

use flux_lsp::config::ServerConfig;
use flux_lsp::{LanguageServer, ServerEvent, install};
use futures::StreamExt;
use futures::channel::mpsc::{self, UnboundedReceiver};
use gpui::{AppContext, AsyncApp, WeakEntity};

use crate::editor::model::lsp::store::{LspStore, Status};

/// Spawns the server off the UI thread (looking for the executable takes a few file checks).
pub(in crate::editor::model::lsp::store) async fn launch(
    config: &ServerConfig,
    root: &Path,
    cx: &mut AsyncApp,
) -> io::Result<(LanguageServer, UnboundedReceiver<ServerEvent>)> {
    let (config, root) = (config.clone(), root.to_path_buf());
    cx.background_spawn(async move { LanguageServer::start(&config, &root) })
        .await
}

pub(in crate::editor::model::lsp::store) fn is_not_found<T>(started: &io::Result<T>) -> bool {
    matches!(started, Err(err) if err.kind() == io::ErrorKind::NotFound)
}

/// A server that is not on the machine: installs it if Flux can, with the progress in the status
/// bar. `true` — installed, start it; otherwise the status says why not.
pub(in crate::editor::model::lsp::store) async fn install_server(
    id: u64,
    config: &ServerConfig,
    cancel: &Arc<AtomicBool>,
    this: &WeakEntity<LspStore>,
    cx: &mut AsyncApp,
) -> bool {
    if config.install.is_none() {
        this.update(cx, |this, cx| this.unavailable(id, cx)).ok();
        return false;
    }
    let automatic = this
        .update(cx, |_, cx| crate::base::settings::auto_install_servers(cx))
        .unwrap_or(false);
    if !automatic {
        this.update(cx, |this, cx| this.set_status(id, Status::NotInstalled, cx))
            .ok();
        return false;
    }
    let checked = cx
        .background_spawn({
            let config = config.clone();
            async move { install::check(&config) }
        })
        .await;
    if let Err(reason) = checked {
        this.update(cx, |this, cx| {
            this.set_status(id, Status::CannotInstall(reason), cx)
        })
        .ok();
        return false;
    }
    let installing = this.update(cx, |this, cx| {
        this.set_status(id, Status::Installing(None), cx)
    });
    if installing.is_err() {
        return false;
    }
    let (sender, mut receiver) = mpsc::unbounded();
    let installed = cx.background_spawn({
        let config = config.clone();
        let cancel = cancel.clone();
        async move {
            let progress = move |progress: install::Progress| {
                sender.unbounded_send(progress).ok();
            };
            install::install(&config, &progress, &cancel)
        }
    });
    // Until the install is over (the sender goes with it): of a burst of updates, the latest.
    while let Some(mut progress) = receiver.next().await {
        while let Ok(newer) = receiver.try_recv() {
            progress = newer;
        }
        let shown = this.update(cx, |this, cx| {
            this.set_status(id, Status::Installing(Some(progress)), cx)
        });
        if shown.is_err() {
            return false;
        }
    }
    match installed.await {
        Ok(()) => {
            this.update(cx, |this, cx| this.installed(id, cx)).ok();
            true
        }
        Err(reason) => {
            this.update(cx, |this, cx| {
                this.set_status(id, Status::InstallFailed(reason), cx)
            })
            .ok();
            false
        }
    }
}
