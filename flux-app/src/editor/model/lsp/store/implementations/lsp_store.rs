use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

use flux_lsp::config::{self, ServerConfig};
use flux_lsp::lsp_types::notification::{DidChangeTextDocument, DidCloseTextDocument};
use flux_lsp::lsp_types::{
    self, DidChangeTextDocumentParams, DidCloseTextDocumentParams, MessageType,
    PublishDiagnosticsParams, TextDocumentContentChangeEvent, TextDocumentIdentifier, Uri,
    VersionedTextDocumentIdentifier,
};
use flux_lsp::pull::{Pulled, PulledReport};
use flux_lsp::{Health, LanguageServer, RequestError, ServerEvent, ServerStatus, position};
use futures::StreamExt;
use futures::channel::oneshot;
use gpui::{App, AppContext, Context, Entity, EntityId, EventEmitter, Task, WeakEntity};

use crate::base::notification_center::NotificationGroup;
use crate::base::notifications::Notification;
use crate::base::settings;
use crate::editor::api::{DiagnosticsChanged, FileServers, LspEvent};
use crate::editor::lsp::status;
use crate::editor::model::lsp::store::{
    BackgroundDocument, LspStore, Progress, RestartStopped, Server, ServerKey, ServerSummary,
    Status, StatusLine, close_documents, document_server, install_reason, install_server,
    is_not_found, launch, open_background_documents, open_document, status_line,
};
use crate::editor::{Editor, diagnostics};
use crate::i18n::{tr, trf};

impl EventEmitter<DiagnosticsChanged> for LspStore {}

/// How many files may be open on servers without an editor ([`LspStore::open_background`]).
const BACKGROUND_LIMIT: usize = 8;

/// A file larger than this is not opened in the background (a server would chew on it).
const BACKGROUND_MAX_BYTES: u64 = 4 << 20;

impl EventEmitter<LspEvent> for LspStore {}

/// Pulled diagnostics (LSP 3.17) are asked for this long after the last edit: typing doesn't ask
/// at every key.
const PULL_DELAY: Duration = Duration::from_millis(250);

/// A pull the server cancelled (`ServerCancelled` with `retriggerRequest`) goes again after this.
const PULL_RETRY: Duration = Duration::from_millis(500);

/// How long an error or warning from a server (`window/showMessage`) stays in the status bar.
const MESSAGE_TIMEOUT: Duration = Duration::from_secs(10);

/// A project problem is told once the server's status stops changing for this long:
/// rust-analyzer says "Failed to discover workspace", then "… Failed to load workspaces" within
/// a fraction of a second — one notification, about the last.
pub(in crate::editor::model::lsp::store) const PROBLEM_SETTLE: Duration =
    Duration::from_millis(1200);

/// A server's name, a workspace root, the folder of a file's nearest `package.json`.
pub(in crate::editor::model::lsp::store) type ActivationKey = (String, PathBuf, Option<PathBuf>);

impl LspStore {
    pub fn new(root: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        let subscriptions = vec![
            // The window closed or the project root changed: the servers are no longer needed.
            cx.on_release(|this, cx| {
                for mut server in this.servers.drain(..) {
                    if let Some(handle) = server.handle.take() {
                        cx.background_executor().spawn(handle.shutdown()).detach();
                    }
                }
            }),
            // Quitting: gpui gives quit handlers a short time; a server that doesn't make it sees
            // its stdin closed when flux exits.
            cx.on_app_quit(|this, _| {
                let shutdowns: Vec<_> = this
                    .servers
                    .iter_mut()
                    .filter_map(|server| server.handle.take())
                    .map(|handle| handle.shutdown())
                    .collect();
                async move {
                    futures::future::join_all(shutdowns).await;
                }
            }),
            // A language plugin turned on or off, installed, removed: other servers.
            cx.observe_global::<crate::base::contributions::Contributions>(|this, cx| {
                this.configs_changed(cx)
            }),
            // The user's settings of servers changed (`settings.json`, the switches in Settings).
            cx.observe_global::<settings::Settings>(|this, cx| this.configs_changed(cx)),
        ];
        Self {
            root,
            configs: crate::editor::lsp::settings::configs(cx),
            user_settings: crate::base::settings::lsp(cx),
            missing_commands: HashSet::new(),
            servers: Vec::new(),
            registered: HashSet::new(),
            editors: Vec::new(),
            next_server_id: 0,
            waiters: Vec::new(),
            background_clock: 0,
            watch: Default::default(),
            activation: Default::default(),
            status_ui: Default::default(),
            _subscriptions: subscriptions,
        }
    }

    /// Opens the editor's document on its servers, starting (or installing) them if needed. Called
    /// by Workspace for every new tab; again (deferred) when the document's path changes.
    pub fn register(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let id = editor.entity_id();
        if self.registered.insert(id) {
            cx.observe_release(editor, move |this, editor, cx| {
                this.released(id, editor, cx)
            })
            .detach();
            self.editors.push(editor.downgrade());
        }
        for server in &mut self.servers {
            server.editors.retain(|e| e.entity_id() != id);
        }
        let store = cx.weak_entity();
        let observed = cx.entity();
        let path = editor.update(cx, |editor, cx| {
            editor.lsp_store = Some(store);
            editor.lsp_observation = Some(cx.observe(&observed, |_, _, cx| cx.notify()));
            // A document still open elsewhere (the store of a previous project root, a restart) is
            // closed; the servers will publish their own diagnostics (plugins' stay).
            if !editor.lsp.is_empty() {
                close_documents(editor);
                editor.diagnostics.clear_servers();
                cx.notify();
            }
            editor.document.path().map(Path::to_path_buf)
        });
        let Some(path) = path else {
            return;
        };
        // Open in an editor now: a background copy of it would be a second didOpen.
        self.close_background(&path);
        let configs: Vec<ServerConfig> = self.servers_for(&path).into_iter().cloned().collect();
        let root = self.server_root(&path);
        for (rank, config) in configs.into_iter().enumerate() {
            let key = ServerKey {
                name: config.name.clone(),
                root: root.clone(),
            };
            let secondary = config.secondary;
            let index = self.ensure_server(config, key, cx);
            let server = &mut self.servers[index];
            server.editors.push(editor.downgrade());
            if server.status == Status::Running {
                open_document(server, editor, rank, secondary, cx);
                let id = server.id;
                self.pull(id, &path, Duration::ZERO, cx);
            }
        }
        cx.notify();
    }

    /// The servers of `path` ([`config::servers_for_path`], the main one first) that its project
    /// wants: one with an `activation` (plugin API 0.4) only where it finds its config files or
    /// dependencies — looked up once per project and `package.json`.
    fn servers_for(&self, path: &Path) -> Vec<&ServerConfig> {
        let configs = config::servers_for_path(&self.configs, path);
        if configs.iter().all(|config| config.activation.is_none()) {
            return configs;
        }
        let root = self.server_root(path);
        let package = config::package_dir(&root, path);
        let mut cache = self.activation.borrow_mut();
        configs
            .into_iter()
            .filter(|config| {
                config.activation.is_none()
                    || *cache
                        .entry((config.name.clone(), root.clone(), package.clone()))
                        .or_insert_with(|| config.activated(&root, package.as_deref()))
            })
            .collect()
    }

    /// Files changed on disk (the project's watcher; `None` — anything may have): a
    /// `package.json` or a file a server's `activation` looks for may start or stop servers.
    pub fn disk_changed(&mut self, paths: Option<&[PathBuf]>, cx: &mut Context<Self>) {
        let patterns: Vec<&str> = self
            .configs
            .iter()
            .filter_map(|config| config.activation.as_ref())
            .flat_map(|activation| activation.files.iter().map(String::as_str))
            .collect();
        if patterns.is_empty() {
            return;
        }
        let relevant = paths.is_none_or(|paths| {
            paths.iter().any(|path| {
                path.file_name()
                    .and_then(|name| name.to_str())
                    .is_some_and(|name| {
                        name == "package.json"
                            || patterns
                                .iter()
                                .any(|pattern| flux_platform::glob::glob_matches(pattern, name))
                    })
            })
        });
        if !relevant {
            return;
        }
        self.activation.borrow_mut().clear();
        self.resync_editors(cx);
        cx.notify();
    }

    /// Each editor's document goes to the servers that serve it now, if they aren't those that do.
    fn resync_editors(&mut self, cx: &mut Context<Self>) {
        self.editors.retain(|editor| editor.upgrade().is_some());
        for editor in self.editors.clone().iter().filter_map(WeakEntity::upgrade) {
            let Some(path) = editor.read(cx).document.path().map(Path::to_path_buf) else {
                continue;
            };
            let mut wanted: Vec<String> = self
                .servers_for(&path)
                .iter()
                .map(|config| config.name.clone())
                .collect();
            let id = editor.entity_id();
            let mut serving: Vec<String> = self
                .servers
                .iter()
                .filter(|server| server.editors.iter().any(|e| e.entity_id() == id))
                .map(|server| server.key.name.clone())
                .collect();
            wanted.sort();
            serving.sort();
            if wanted != serving {
                self.register(&editor, cx);
            }
        }
    }

    /// The language plugins bring other servers: those whose config is gone stop, those whose
    /// config changed start again with it, and each document is opened on the servers that serve
    /// it now.
    fn configs_changed(&mut self, cx: &mut Context<Self>) {
        let configs = crate::editor::lsp::settings::configs(cx);
        let user_settings = crate::base::settings::lsp(cx);
        if configs == self.configs {
            self.user_settings = user_settings;
            return;
        }
        let old = std::mem::replace(&mut self.configs, configs);
        let old_user = std::mem::replace(&mut self.user_settings, user_settings);
        // A command that was missing may be there now, or another one is set.
        self.missing_commands.clear();
        // One server per name and root: each name once.
        let mut names: Vec<String> = self
            .servers
            .iter()
            .map(|server| server.key.name.clone())
            .collect();
        names.sort();
        names.dedup();
        for name in names {
            let before = old.iter().find(|config| config.name == name);
            // The user changed this server's settings (rather than a plugin its config): say what
            // came of it.
            let by_user = old_user.get(&name) != self.user_settings.get(&name);
            match self.configs.iter().find(|config| config.name == name) {
                None => {
                    self.stop_named(&name, cx);
                    if by_user {
                        self.tell(trf("{0} is turned off", &[&name]), cx);
                    }
                }
                Some(after) if before != Some(after) => {
                    let after = after.clone();
                    if before.is_some_and(|before| config::differs_only_in_settings(before, &after))
                    {
                        self.update_settings_named(&after, cx);
                        if by_user {
                            self.tell(trf("{0}: new settings applied", &[&name]), cx);
                        }
                    } else {
                        self.restart_named(&name, cx);
                        if by_user {
                            self.tell(trf("{0} restarted with new settings", &[&name]), cx);
                        }
                    }
                }
                Some(_) => {}
            }
        }
        // Another activation may hold for the new configs.
        self.activation.borrow_mut().clear();
        self.resync_editors(cx);
        cx.notify();
    }

    /// The user changed only the `settings` of the servers named so: those running take them without
    /// a restart (`workspace/didChangeConfiguration`); one not spawned yet (being installed, failed)
    /// starts again with them.
    fn update_settings_named(&mut self, config: &ServerConfig, cx: &mut Context<Self>) {
        let mut again = Vec::new();
        for server in self
            .servers
            .iter()
            .filter(|server| server.key.name == config.name)
        {
            match &server.handle {
                Some(handle) => {
                    handle.set_settings(config::workspace_settings(config, &server.key.root))
                }
                None => again.push(server.key.clone()),
            }
        }
        for key in again {
            self.restart_server(&key, Vec::new(), cx);
        }
    }

    /// A short note about what the user's settings did to a server.
    fn tell(&mut self, title: String, cx: &mut Context<Self>) {
        let notification = Notification::info(title)
            .transient()
            .group(NotificationGroup::LanguageServers);
        cx.emit(LspEvent::Notify(notification));
    }

    /// The user's own command for the server isn't there: the server stops with the reason, and the
    /// user hears of it once, with the way to the setting (Flux doesn't install a server in place of
    /// the user's own).
    fn own_command_missing(&mut self, id: u64, command: String, cx: &mut Context<Self>) {
        let Some(server) = self.server_mut(id) else {
            return;
        };
        let name = server.key.name.clone();
        let reason = trf("{0} not found", &[&command]);
        server.status = Status::Failed(reason.clone());
        if self.missing_commands.insert((name.clone(), command)) {
            let notification = Notification::error(trf("{0} stopped", &[&name]))
                .body(reason)
                .action(
                    tr("Configure…"),
                    crate::editor::lsp::settings::ConfigureServer { name },
                )
                .group(NotificationGroup::LanguageServers);
            cx.emit(LspEvent::Notify(notification));
        }
        cx.notify();
    }

    /// The server `key` (its index): the running one, or a new one — also in place of one that
    /// exited, failed to install, or couldn't be installed earlier (with its old documents).
    fn ensure_server(
        &mut self,
        config: ServerConfig,
        key: ServerKey,
        cx: &mut Context<Self>,
    ) -> usize {
        match self.servers.iter().position(|server| server.key == key) {
            Some(index) if self.servers[index].status.retried_on_open() => {
                let mut old = self.servers.remove(index);
                let mut server = self.start_server(config, key, cx);
                server.editors = std::mem::take(&mut old.editors);
                self.servers.push(server);
                self.servers.len() - 1
            }
            Some(index) => index,
            None => {
                let server = self.start_server(config, key, cx);
                self.servers.push(server);
                self.servers.len() - 1
            }
        }
    }

    /// Stops the server of the editor's document and starts it again (also finds a server installed
    /// since the last attempt). Its documents are opened on the new one.
    pub fn restart(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let Some(path) = editor.read(cx).document.path().map(Path::to_path_buf) else {
            return;
        };
        let names: Vec<String> = self
            .servers_for(&path)
            .iter()
            .map(|config| config.name.clone())
            .collect();
        if names.is_empty() {
            editor.update(cx, |editor, cx| {
                editor.show_status(tr("No language server for this file").into(), cx)
            });
            return;
        }
        let root = self.server_root(&path);
        for name in &names {
            let key = ServerKey {
                name: name.clone(),
                root: root.clone(),
            };
            self.restart_server(&key, vec![editor.downgrade()], cx);
        }
        let message = trf("Restarting {0}…", &[&names.join(", ")]);
        editor.update(cx, |editor, cx| editor.show_status(message.into(), cx));
    }

    /// Every server starts again (also those that were not installed).
    pub(in crate::editor::model::lsp::store) fn restart_all(&mut self, cx: &mut Context<Self>) {
        let keys: Vec<ServerKey> = self
            .servers
            .iter()
            .map(|server| server.key.clone())
            .collect();
        for key in keys {
            self.restart_server(&key, Vec::new(), cx);
        }
    }

    /// The stopped servers, and those that failed to install, start again (a click on the status
    /// bar).
    pub fn restart_failed(&mut self, cx: &mut Context<Self>) {
        let failed: Vec<ServerKey> = self
            .servers
            .iter()
            .filter(|server| matches!(server.status, Status::Failed(_) | Status::InstallFailed(_)))
            .map(|server| server.key.clone())
            .collect();
        for key in failed {
            self.restart_server(&key, Vec::new(), cx);
        }
    }

    /// Stops the server `key`, if there is one, and registers its editors and `editors` again: on a
    /// new process, found anew in `PATH`.
    fn restart_server(
        &mut self,
        key: &ServerKey,
        mut editors: Vec<WeakEntity<Editor>>,
        cx: &mut Context<Self>,
    ) {
        if let Some(index) = self.servers.iter().position(|server| server.key == *key) {
            let mut server = self.servers.remove(index);
            let id = server.id;
            for editor in server.editors.iter().filter_map(WeakEntity::upgrade) {
                editor.update(cx, |editor, cx| {
                    editor.lsp.retain(|doc| doc.server_id != id);
                    editor.diagnostics.clear_owner(id);
                    cx.notify();
                });
            }
            if let Some(handle) = server.handle.take() {
                cx.background_spawn(handle.shutdown()).detach();
            }
            editors.extend(std::mem::take(&mut server.editors));
        }
        let mut seen = HashSet::new();
        for editor in editors.iter().filter_map(WeakEntity::upgrade) {
            if seen.insert(editor.entity_id()) {
                self.register(&editor, cx);
            }
        }
        if let Some(server) = self.servers.iter_mut().find(|server| server.key == *key) {
            server.announce_unavailable = true;
        }
        cx.notify();
    }

    /// Servers named `name` start again, with their documents: after Settings installed or updated
    /// it.
    pub fn restart_named(&mut self, name: &str, cx: &mut Context<Self>) {
        let keys: Vec<ServerKey> = self
            .servers
            .iter()
            .filter(|server| server.key.name == name)
            .map(|server| server.key.clone())
            .collect();
        for key in keys {
            self.restart_server(&key, Vec::new(), cx);
        }
    }

    /// Servers that weren't installed while automatic installation was off try again: it was just
    /// turned on.
    pub fn retry_not_installed(&mut self, cx: &mut Context<Self>) {
        let keys: Vec<ServerKey> = self
            .servers
            .iter()
            .filter(|server| server.status == Status::NotInstalled)
            .map(|server| server.key.clone())
            .collect();
        for key in keys {
            self.restart_server(&key, Vec::new(), cx);
        }
    }

    /// Stops the servers named `name` (Settings deleted it): their documents stay without it; a
    /// file opened later starts it again (and installs it, if automatic installation is on).
    pub fn stop_named(&mut self, name: &str, cx: &mut Context<Self>) {
        let (stopped, kept): (Vec<Server>, Vec<Server>) = std::mem::take(&mut self.servers)
            .into_iter()
            .partition(|server| server.key.name == name);
        self.servers = kept;
        for mut server in stopped {
            let id = server.id;
            for editor in server.editors.iter().filter_map(WeakEntity::upgrade) {
                editor.update(cx, |editor, cx| {
                    editor.lsp.retain(|doc| doc.server_id != id);
                    editor.diagnostics.clear_owner(id);
                    cx.notify();
                });
            }
            if let Some(handle) = server.handle.take() {
                cx.background_spawn(handle.shutdown()).detach();
            }
        }
        cx.notify();
    }

    /// The workspace root of a server for `path`.
    fn server_root(&self, path: &Path) -> PathBuf {
        if let Some(root) = &self.root {
            return root.clone();
        }
        let dir = path.parent().unwrap_or(path);
        flux_search::find_vcs_root(dir).unwrap_or_else(|| dir.to_path_buf())
    }

    /// Spawns the server in the background (looking for the executable takes a few file checks);
    /// one that is not on the machine is installed first, if Flux can. Then reads its events.
    fn start_server(
        &mut self,
        config: ServerConfig,
        key: ServerKey,
        cx: &mut Context<Self>,
    ) -> Server {
        let id = self.next_server_id;
        self.next_server_id += 1;
        let root = key.root.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        let own_command = crate::editor::lsp::settings::own_command(&config.name, cx);
        let task = cx.spawn({
            let cancel = cancel.clone();
            async move |this, cx| {
                let mut started = launch(&config, &root, cx).await;
                if is_not_found(&started)
                    && let Some(command) = own_command
                {
                    this.update(cx, |this, cx| this.own_command_missing(id, command, cx))
                        .ok();
                    return;
                }
                if is_not_found(&started) {
                    if !install_server(id, &config, &cancel, &this, cx).await {
                        return;
                    }
                    started = launch(&config, &root, cx).await;
                    if is_not_found(&started) {
                        let reason = "installed, but the server was not found".to_string();
                        this.update(cx, |this, cx| {
                            this.set_status(id, Status::InstallFailed(reason), cx)
                        })
                        .ok();
                        return;
                    }
                }
                let mut events = match started {
                    Err(err) => {
                        this.update(cx, |this, cx| this.exited(id, err.to_string(), cx))
                            .ok();
                        return;
                    }
                    Ok((handle, events)) => {
                        let spawned = this.update(cx, |this, _| match this.server_mut(id) {
                            Some(server) => {
                                server.handle = Some(handle.clone());
                                true
                            }
                            None => false,
                        });
                        // Replaced or the store is gone while the process was starting.
                        if !matches!(spawned, Ok(true)) {
                            cx.background_spawn(handle.shutdown()).detach();
                            return;
                        }
                        events
                    }
                };
                while let Some(event) = events.next().await {
                    if this
                        .update(cx, |this, cx| this.server_event(id, event, cx))
                        .is_err()
                    {
                        break;
                    }
                }
            }
        });
        Server {
            id,
            key,
            status: Status::Starting,
            handle: None,
            editors: Vec::new(),
            unopened: HashMap::new(),
            published: HashMap::new(),
            background: Vec::new(),
            pulls: HashMap::new(),
            progress: Vec::new(),
            message: None,
            message_timer: None,
            announce_unavailable: false,
            health: None,
            notified: None,
            notify_task: None,
            log: None,
            cancel,
            _task: task,
        }
    }

    pub(in crate::editor::model::lsp::store) fn set_status(
        &mut self,
        id: u64,
        status: Status,
        cx: &mut Context<Self>,
    ) {
        if let Some(server) = self.server_mut(id) {
            if let Status::InstallFailed(reason) = &status {
                let notification =
                    Notification::error(trf("Couldn't install {0}", &[&server.key.name]))
                        .body(install_reason(reason))
                        .action(tr("Restart"), RestartStopped);
                cx.emit(LspEvent::Notify(
                    notification.group(NotificationGroup::LanguageServers),
                ));
            }
            server.status = status;
            cx.notify();
        }
    }

    /// A server Flux installed (its version, if the installer knows it, is in Settings).
    pub(in crate::editor::model::lsp::store) fn installed(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
    ) {
        if let Some(server) = self.server_mut(id) {
            let notification = Notification::success(trf("Installed {0}", &[&server.key.name]))
                .group(NotificationGroup::LanguageServers);
            cx.emit(LspEvent::Notify(notification));
        }
    }

    fn server_mut(&mut self, id: u64) -> Option<&mut Server> {
        self.servers.iter_mut().find(|server| server.id == id)
    }

    /// The executable was not found: silence, unless the user asked for this server explicitly.
    pub(in crate::editor::model::lsp::store) fn unavailable(
        &mut self,
        id: u64,
        cx: &mut Context<Self>,
    ) {
        let Some(server) = self.server_mut(id) else {
            return;
        };
        server.status = Status::Unavailable;
        if server.announce_unavailable {
            let message = trf("{0} is not installed", &[&server.key.name]);
            for editor in server.editors.iter().filter_map(WeakEntity::upgrade) {
                let message = message.clone().into();
                editor.update(cx, |editor, cx| editor.show_status(message, cx));
            }
        }
        cx.notify();
    }

    fn server_event(&mut self, id: u64, event: ServerEvent, cx: &mut Context<Self>) {
        match event {
            ServerEvent::Initialized => {
                let Some(server) = self.servers.iter().find(|server| server.id == id) else {
                    return;
                };
                let name = server.key.name.clone();
                let editors: Vec<(Entity<Editor>, usize, bool)> = server
                    .editors
                    .iter()
                    .filter_map(WeakEntity::upgrade)
                    .map(|editor| {
                        let place = editor
                            .read(cx)
                            .document
                            .path()
                            .map(|path| self.place_of(path, &name))
                            .unwrap_or((0, false));
                        (editor, place.0, place.1)
                    })
                    .collect();
                let server = self.server_mut(id).expect("found above");
                server.status = Status::Running;
                if let Some(handle) = &server.handle {
                    server.log = Some(handle.log());
                }
                for (editor, rank, secondary) in &editors {
                    open_document(server, editor, *rank, *secondary, cx);
                }
                open_background_documents(server, cx);
                self.pull_all(id, Duration::ZERO, cx);
                cx.notify();
            }
            ServerEvent::DiagnosticsRefresh => self.pull_all(id, Duration::ZERO, cx),
            ServerEvent::ApplyEdit(request) => {
                let Some(server) = self.server_mut(id).and_then(|server| server.handle.clone())
                else {
                    return;
                };
                cx.emit(LspEvent::ApplyEdit { server, request });
            }
            ServerEvent::Diagnostics(params) => self.publish_diagnostics(id, params, cx),
            ServerEvent::Progress {
                token,
                title,
                message,
                percentage,
                done,
            } => {
                let Some(server) = self.server_mut(id) else {
                    return;
                };
                let index = server.progress.iter().position(|p| p.token == token);
                match (index, done) {
                    (Some(index), true) => {
                        server.progress.remove(index);
                    }
                    (None, true) => {}
                    (Some(index), false) => {
                        let progress = &mut server.progress[index];
                        progress.title = title.or(progress.title.take());
                        progress.message = message.or(progress.message.take());
                        progress.percentage = percentage.or(progress.percentage);
                    }
                    (None, false) => server.progress.push(Progress {
                        token,
                        title,
                        message,
                        percentage,
                    }),
                }
                cx.notify();
            }
            ServerEvent::Message { kind, text } => {
                if kind != MessageType::ERROR && kind != MessageType::WARNING {
                    return;
                }
                let timer = cx.spawn(async move |this, cx| {
                    cx.background_executor().timer(MESSAGE_TIMEOUT).await;
                    this.update(cx, |this, cx| {
                        if let Some(server) = this.server_mut(id) {
                            server.message = None;
                            cx.notify();
                        }
                    })
                    .ok();
                });
                let Some(server) = self.server_mut(id) else {
                    return;
                };
                // An error the server shows is an event of its own (a broken project file); a
                // repeat of the one on screen is not.
                let repeat = server
                    .message
                    .as_ref()
                    .is_some_and(|(_, shown)| *shown == text);
                if kind == MessageType::ERROR && !repeat {
                    let notification = Notification::error(server.key.name.clone())
                        .body(text.clone())
                        .group(NotificationGroup::LanguageServers);
                    cx.emit(LspEvent::Notify(notification));
                }
                let server = self.server_mut(id).expect("checked above");
                server.message = Some((kind, text));
                server.message_timer = Some(timer);
                cx.notify();
            }
            ServerEvent::Exited { reason } => self.exited(id, reason, cx),
            ServerEvent::Status(status) => self.server_status(id, status, cx),
            ServerEvent::WatchersChanged => self.update_watch(cx),
        }
    }

    /// rust-analyzer's `experimental/serverStatus`: the status bar shows a problem at once; a
    /// notification tells it once the status settles, and goes when the problem is over.
    fn server_status(&mut self, id: u64, status: ServerStatus, cx: &mut Context<Self>) {
        let Some(server) = self.server_mut(id) else {
            return;
        };
        let healthy = status.health == Health::Ok;
        server.health = Some(status);
        if healthy {
            server.notify_task = None;
            if server.notified.take().is_some() {
                let name = server.key.name.clone();
                cx.emit(LspEvent::Resolved { server: name });
            }
        } else {
            server.notify_task = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(PROBLEM_SETTLE).await;
                this.update(cx, |this, cx| this.tell_problem(id, cx)).ok();
            }));
        }
        cx.notify();
    }

    /// The settled project problem of the server, as a notification (once per problem; a new one
    /// replaces the previous card).
    fn tell_problem(&mut self, id: u64, cx: &mut Context<Self>) {
        let Some(server) = self.server_mut(id) else {
            return;
        };
        server.notify_task = None;
        let Some(status) = server
            .health
            .clone()
            .filter(|status| status.health != Health::Ok)
        else {
            return;
        };
        let problem = (status.health, status.message.clone().unwrap_or_default());
        if server.notified.as_ref() == Some(&problem) {
            return;
        }
        let key = server.key.clone();
        let last_error = server
            .log
            .clone()
            .or_else(|| server.handle.as_ref().map(LanguageServer::log))
            .and_then(|log| log.last_error());
        if server.notified.replace(problem).is_some() {
            cx.emit(LspEvent::Resolved {
                server: key.name.clone(),
            });
        }
        let notification = status::problem_notification(&key, &status, last_error);
        cx.emit(LspEvent::Notify(notification));
    }

    /// The servers that watch files changed (registered, dropped, stopped): the watchers follow
    /// their roots.
    fn update_watch(&mut self, cx: &mut Context<Self>) {
        let roots: Vec<PathBuf> = self
            .servers
            .iter()
            .filter(|server| {
                server.status == Status::Running
                    && server
                        .handle
                        .as_ref()
                        .is_some_and(LanguageServer::watches_files)
            })
            .map(|server| server.key.root.clone())
            .collect();
        let store = cx.weak_entity();
        self.watch.set_roots(roots, store, cx);
    }

    /// The running servers that watch files: the watcher sends them the changes on disk.
    pub(crate) fn watching_servers(&self) -> Vec<LanguageServer> {
        self.servers
            .iter()
            .filter(|server| server.status == Status::Running)
            .filter_map(|server| server.handle.clone())
            .filter(LanguageServer::watches_files)
            .collect()
    }

    /// The server is gone: its documents are no longer open anywhere, their diagnostics are stale.
    fn exited(&mut self, id: u64, reason: String, cx: &mut Context<Self>) {
        let Some(server) = self.server_mut(id) else {
            return;
        };
        let notification = Notification::error(trf("{0} stopped", &[&server.key.name]))
            .body(reason.clone())
            .action(tr("Restart"), RestartStopped)
            .group(NotificationGroup::LanguageServers);
        server.status = Status::Failed(reason);
        if let Some(handle) = server.handle.take() {
            server.log = Some(handle.log());
        }
        server.progress.clear();
        server.health = None;
        server.notify_task = None;
        let resolved = server.notified.take().map(|_| server.key.name.clone());
        let mut changed: Vec<PathBuf> = server.unopened.keys().cloned().collect();
        changed.extend(server.published.keys().cloned());
        server.unopened.clear();
        server.published.clear();
        server.background.clear();
        server.pulls.clear();
        let editors: Vec<_> = server
            .editors
            .iter()
            .filter_map(WeakEntity::upgrade)
            .collect();
        for editor in editors {
            editor.update(cx, |editor, cx| {
                editor.lsp.retain(|doc| doc.server_id != id);
                editor.diagnostics.clear_owner(id);
                changed.extend(editor.document.path().map(Path::to_path_buf));
                cx.notify();
            });
        }
        changed.sort();
        changed.dedup();
        if !changed.is_empty() {
            cx.emit(DiagnosticsChanged(changed));
        }
        if let Some(server) = resolved {
            cx.emit(LspEvent::Resolved { server });
        }
        cx.emit(LspEvent::Notify(notification));
        self.update_watch(cx);
        cx.notify();
    }

    fn publish_diagnostics(
        &mut self,
        id: u64,
        params: PublishDiagnosticsParams,
        cx: &mut Context<Self>,
    ) {
        let Some(path) = position::path_from_uri(&params.uri) else {
            return;
        };
        let Some(server) = self.server_mut(id) else {
            return;
        };
        let editor = server
            .editors
            .iter()
            .filter_map(WeakEntity::upgrade)
            .find(|editor| {
                let editor = editor.read(cx);
                editor.lsp.iter().any(|doc| doc.server_id == id)
                    && editor.document.path() == Some(path.as_path())
            });
        let accepted = match editor {
            None => {
                // A background document's: only for its current text.
                let current = server
                    .background
                    .iter()
                    .find(|doc| doc.path == path)
                    .is_none_or(|doc| params.version.is_none_or(|v| v == doc.version));
                if current {
                    if params.diagnostics.is_empty() {
                        server.unopened.remove(&path);
                    } else {
                        server
                            .unopened
                            .insert(path.clone(), params.diagnostics.clone());
                    }
                }
                current
            }
            Some(editor) => editor.update(cx, |editor, cx| {
                let Some(document) = editor.lsp.iter().find(|doc| doc.server_id == id) else {
                    return false;
                };
                // For an older text: the server will publish again for the current one; until
                // then the old diagnostics follow the edits.
                if params.version.is_some_and(|v| v != document.version) {
                    return false;
                }
                let items = diagnostics::from_lsp(editor.document.text(), &params.diagnostics);
                editor.diagnostics.set(id, items);
                cx.notify();
                true
            }),
        };
        if !accepted {
            return;
        }
        let server = self.server_mut(id).expect("found above");
        if params.diagnostics.is_empty() {
            server.published.remove(&path);
        } else {
            server.published.insert(path.clone(), params.diagnostics);
        }
        cx.emit(DiagnosticsChanged(vec![path.clone()]));
        // Those waiting for this file learn that its diagnostics are fresh.
        self.wake_waiters(&path);
    }

    // --- Pulled diagnostics (LSP 3.17) ---

    /// Place of server `name` among the servers of `path` (0 — the main one) and whether it is a
    /// helper ([`ServerConfig::secondary`]).
    fn place_of(&self, path: &Path, name: &str) -> (usize, bool) {
        let configs = self.servers_for(path);
        configs
            .iter()
            .position(|config| config.name == name)
            .map_or((usize::MAX, false), |rank| (rank, configs[rank].secondary))
    }

    /// Every document open on the server pulls its diagnostics again (after `delay`): it has just
    /// started, or asked for it (`workspace/diagnostic/refresh`).
    fn pull_all(&mut self, id: u64, delay: Duration, cx: &mut Context<Self>) {
        let Some(server) = self.servers.iter().find(|server| server.id == id) else {
            return;
        };
        let mut paths: Vec<PathBuf> = server
            .editors
            .iter()
            .filter_map(WeakEntity::upgrade)
            .filter_map(|editor| editor.read(cx).document.path().map(Path::to_path_buf))
            .collect();
        paths.extend(server.background.iter().map(|doc| doc.path.clone()));
        paths.sort();
        paths.dedup();
        for path in paths {
            self.pull(id, &path, delay, cx);
        }
    }

    /// Edits of `path` on the servers `ids`: their diagnostics are pulled again once typing
    /// pauses ([`schedule_pull`]).
    ///
    /// [`schedule_pull`]: crate::editor::model::lsp::store::implementations::document_changes::schedule_pull
    pub(crate) fn edited(&mut self, ids: &[u64], path: &Path, cx: &mut Context<Self>) {
        for &id in ids {
            self.pull(id, path, PULL_DELAY, cx);
        }
    }

    /// The text of `path` the server `id` has (an editor's or a background copy's): its URI and
    /// version.
    fn open_text(&self, id: u64, path: &Path, cx: &App) -> Option<(LanguageServer, Uri, i32)> {
        let server = self.servers.iter().find(|server| server.id == id)?;
        let handle = server.handle.clone()?;
        for editor in server.editors.iter().filter_map(WeakEntity::upgrade) {
            let editor = editor.read(cx);
            if editor.document.path() != Some(path) {
                continue;
            }
            if let Some(doc) = editor.lsp.iter().find(|doc| doc.server_id == id) {
                return Some((handle, doc.uri.clone(), doc.version));
            }
        }
        let doc = server
            .background
            .iter()
            .find(|doc| doc.path == path && doc.opened)?;
        Some((handle, doc.uri.clone(), doc.version))
    }

    /// Asks the server `id` for the problems of `path` after `delay` (`textDocument/diagnostic`),
    /// if it pulls them and has the file open; a pull waiting or in flight for it gives way.
    fn pull(&mut self, id: u64, path: &Path, delay: Duration, cx: &mut Context<Self>) {
        let Some((handle, uri, version)) = self.open_text(id, path, cx) else {
            return;
        };
        if !handle.pulls_diagnostics() {
            return;
        }
        let Some(server) = self.server_mut(id) else {
            return;
        };
        let pull = server.pulls.entry(path.to_path_buf()).or_default();
        let previous = pull.result_id.clone();
        let path = path.to_path_buf();
        pull.task = Some(cx.spawn(async move |this, cx| {
            if !delay.is_zero() {
                cx.background_executor().timer(delay).await;
            }
            let result = handle.pull_diagnostics(uri.clone(), previous).await;
            this.update(cx, |this, cx| {
                this.pulled(id, path, uri, version, result, cx)
            })
            .ok();
        }));
    }

    /// The answer to a pull of `path` at `version`: problems land where published ones do; the
    /// result ids are kept while they are of the current text; a cancelled pull goes again.
    fn pulled(
        &mut self,
        id: u64,
        path: PathBuf,
        uri: Uri,
        version: i32,
        result: Result<Pulled, RequestError>,
        cx: &mut Context<Self>,
    ) {
        let current = self
            .open_text(id, &path, cx)
            .is_some_and(|(_, _, now)| now == version);
        let pulled = match result {
            Ok(pulled) => pulled,
            Err(error) => {
                if error.retrigger() {
                    self.pull(id, &path, PULL_RETRY, cx);
                } else if !error.is_outdated()
                    && let Some(server) = self.server_mut(id)
                    && let Some(log) = server.handle.as_ref().map(LanguageServer::log)
                {
                    log.push(
                        flux_lsp::LogSource::Flux,
                        &format!("textDocument/diagnostic failed: {error}"),
                    );
                }
                return;
            }
        };
        if let Some(pull) = self
            .server_mut(id)
            .and_then(|server| server.pulls.get_mut(&path))
        {
            pull.task = None;
        }
        match pulled.report {
            Some(PulledReport::Full { result_id, items }) => {
                if current {
                    self.keep_result_id(id, &path, result_id);
                }
                let params = PublishDiagnosticsParams {
                    uri,
                    diagnostics: items,
                    version: Some(version),
                };
                self.publish_diagnostics(id, params, cx);
            }
            Some(PulledReport::Unchanged { result_id }) => {
                if current {
                    self.keep_result_id(id, &path, Some(result_id));
                }
                // The problems shown are fresh: those waiting for them learn it.
                self.wake_waiters(&path);
            }
            None => {}
        }
        for (related, report) in pulled.related {
            let Some(related_path) = position::path_from_uri(&related) else {
                continue;
            };
            if related_path == path {
                continue;
            }
            match report {
                PulledReport::Full { result_id, items } => {
                    self.keep_result_id(id, &related_path, result_id);
                    let params = PublishDiagnosticsParams {
                        uri: related,
                        diagnostics: items,
                        version: None,
                    };
                    self.publish_diagnostics(id, params, cx);
                }
                PulledReport::Unchanged { result_id } => {
                    self.keep_result_id(id, &related_path, Some(result_id))
                }
            }
        }
    }

    fn keep_result_id(&mut self, id: u64, path: &Path, result_id: Option<String>) {
        if let Some(server) = self.server_mut(id) {
            server
                .pulls
                .entry(path.to_path_buf())
                .or_default()
                .result_id = result_id;
        }
    }

    /// Those waiting for the diagnostics of `path` learn that they are fresh.
    fn wake_waiters(&mut self, path: &Path) {
        let (ready, waiting): (Vec<_>, Vec<_>) = std::mem::take(&mut self.waiters)
            .into_iter()
            .partition(|(waited, _)| waited == path);
        self.waiters = waiting;
        for (_, waiter) in ready {
            let _ = waiter.send(());
        }
    }

    // --- Files without an editor (part 9.2: Flux's tools for Claude) ---

    /// Opens `path` on the servers of its language without an editor (starting them if needed),
    /// or marks it used if it is open already; its diagnostics then come like those of any file
    /// nobody opened. `false` — no server serves the file, or it is too big; `true` too when an
    /// editor has it open (it is on its servers already).
    pub fn open_background(&mut self, path: &Path, cx: &mut Context<Self>) -> bool {
        let configs: Vec<ServerConfig> = self.servers_for(path).into_iter().cloned().collect();
        if configs.is_empty() {
            return false;
        }
        if self.editor_for_path(path, cx).is_some() {
            return true;
        }
        if std::fs::metadata(path).map_or(true, |meta| meta.len() > BACKGROUND_MAX_BYTES) {
            return false;
        }
        self.background_clock += 1;
        let used = self.background_clock;
        let root = self.server_root(path);
        for config in configs {
            let key = ServerKey {
                name: config.name.clone(),
                root: root.clone(),
            };
            let index = self.ensure_server(config, key, cx);
            let server = &mut self.servers[index];
            if let Some(doc) = server.background.iter_mut().find(|doc| doc.path == path) {
                doc.used = used;
                continue;
            }
            server.background.push(BackgroundDocument {
                path: path.to_path_buf(),
                uri: position::uri_from_path(path),
                version: 0,
                opened: false,
                used,
            });
            if server.status == Status::Running {
                open_background_documents(server, cx);
                let id = server.id;
                self.pull(id, path, Duration::ZERO, cx);
            }
        }
        self.trim_background();
        cx.notify();
        true
    }

    /// The file of a background document changed on disk (an edit of Claude): the servers get the
    /// new text. `false` — it isn't open in the background.
    pub fn refresh_background(&mut self, path: &Path, cx: &mut Context<Self>) -> bool {
        let mut found = false;
        let mut pulled = Vec::new();
        let mut text = None;
        for server in &mut self.servers {
            let Some(handle) = server.handle.clone() else {
                continue;
            };
            let Some(doc) = server
                .background
                .iter_mut()
                .find(|doc| doc.path == path && doc.opened)
            else {
                continue;
            };
            found = true;
            let Some(text) = text.get_or_insert_with(|| std::fs::read_to_string(path).ok()) else {
                continue;
            };
            doc.version += 1;
            handle.notify::<DidChangeTextDocument>(DidChangeTextDocumentParams {
                text_document: VersionedTextDocumentIdentifier {
                    uri: doc.uri.clone(),
                    version: doc.version,
                },
                content_changes: vec![TextDocumentContentChangeEvent {
                    range: None,
                    range_length: None,
                    text: text.clone(),
                }],
            });
            pulled.push(server.id);
        }
        for id in pulled {
            self.pull(id, path, PULL_DELAY, cx);
        }
        found
    }

    /// Resolves at the next diagnostics a server publishes for `path` (for its current text).
    pub fn wait_diagnostics(&mut self, path: &Path) -> oneshot::Receiver<()> {
        let (sender, receiver) = oneshot::channel();
        self.waiters.retain(|(_, waiter)| !waiter.is_canceled());
        self.waiters.push((path.to_path_buf(), sender));
        receiver
    }

    /// What `server_id` last published for `path`, as it sent it.
    pub fn published(&self, server_id: u64, path: &Path) -> Option<&[lsp_types::Diagnostic]> {
        let server = self.servers.iter().find(|server| server.id == server_id)?;
        server.published.get(path).map(Vec::as_slice)
    }

    /// Every file with diagnostics that no editor shows (files the servers checked, background
    /// documents): the path, the server's name, the diagnostics as sent.
    pub fn unopened_diagnostics(&self) -> Vec<(PathBuf, String, Vec<lsp_types::Diagnostic>)> {
        let mut files: Vec<_> = self
            .servers
            .iter()
            .flat_map(|server| {
                server.unopened.iter().map(|(path, diagnostics)| {
                    (path.clone(), server.key.name.clone(), diagnostics.clone())
                })
            })
            .collect();
        files.sort_by(|a, b| a.0.cmp(&b.0).then_with(|| a.1.cmp(&b.1)));
        files
    }

    /// The main server of `path` with the file open on it (in an editor or in the background),
    /// and the text it has: the editor's (with unsaved changes) or the background copy's (the disk).
    pub fn file_server(&self, path: &Path, cx: &App) -> Option<(LanguageServer, Uri)> {
        if let Some(editor) = self.editor_for_path(path, cx) {
            return document_server(editor.read(cx));
        }
        let main = self.servers_for(path).first()?.name.clone();
        let root = self.server_root(path);
        let server = self
            .servers
            .iter()
            .find(|server| server.key.name == main && server.key.root == root)?;
        let doc = server
            .background
            .iter()
            .find(|doc| doc.path == path && doc.opened)?;
        Some((server.handle.clone()?, doc.uri.clone()))
    }

    /// The running servers (one per name and root), for requests about the whole workspace
    /// (`workspace/symbol`).
    pub fn running_servers(&self) -> Vec<LanguageServer> {
        self.servers
            .iter()
            .filter(|server| server.status == Status::Running)
            .filter_map(|server| server.handle.clone())
            .collect()
    }

    /// Why `path` has no server to ask yet (starting, installing, not installed), as
    /// [`Self::waiting`] says it for an editor; `None` — running, or no server serves it.
    pub fn file_waiting(&self, path: &Path) -> Option<FileServers> {
        let configs = self.servers_for(path);
        let main = configs.first()?;
        let root = self.server_root(path);
        let Some(server) = self
            .servers
            .iter()
            .find(|server| server.key.name == main.name && server.key.root == root)
        else {
            return Some(FileServers::Starting(main.name.clone()));
        };
        let name = server.key.name.clone();
        Some(match &server.status {
            Status::Running => return None,
            Status::Starting | Status::Installing(_) => FileServers::Starting(name),
            Status::Unavailable | Status::CannotInstall(_) | Status::NotInstalled => {
                FileServers::Missing(name)
            }
            Status::InstallFailed(reason) | Status::Failed(reason) => {
                FileServers::Failed(name, reason.clone())
            }
            Status::Stopped => FileServers::Failed(name, tr("Stopped").to_string()),
        })
    }

    /// Whether any server serves files like `path`.
    pub fn serves(&self, path: &Path) -> bool {
        !self.servers_for(path).is_empty()
    }

    /// The editor that has `path` open on its servers.
    fn editor_for_path(&self, path: &Path, cx: &App) -> Option<Entity<Editor>> {
        self.servers
            .iter()
            .flat_map(|server| server.editors.iter().filter_map(WeakEntity::upgrade))
            .find(|editor| editor.read(cx).document.path() == Some(path))
    }

    /// Closes the background copies of `path` (an editor opens it now).
    fn close_background(&mut self, path: &Path) {
        for server in &mut self.servers {
            let (closed, kept): (Vec<_>, Vec<_>) = std::mem::take(&mut server.background)
                .into_iter()
                .partition(|doc| doc.path == path);
            server.background = kept;
            if let Some(handle) = &server.handle {
                for doc in closed.into_iter().filter(|doc| doc.opened) {
                    handle.notify::<DidCloseTextDocument>(DidCloseTextDocumentParams {
                        text_document: TextDocumentIdentifier { uri: doc.uri },
                    });
                }
            }
        }
    }

    /// Keeps the [`BACKGROUND_LIMIT`] most recently used background files open.
    fn trim_background(&mut self) {
        let mut paths: Vec<(u64, PathBuf)> = Vec::new();
        for doc in self.servers.iter().flat_map(|server| &server.background) {
            match paths.iter_mut().find(|(_, path)| *path == doc.path) {
                Some((used, _)) => *used = (*used).max(doc.used),
                None => paths.push((doc.used, doc.path.clone())),
            }
        }
        if paths.len() <= BACKGROUND_LIMIT {
            return;
        }
        paths.sort();
        let excess = paths.len() - BACKGROUND_LIMIT;
        for (_, path) in paths.into_iter().take(excess) {
            self.close_background(&path);
            for server in &mut self.servers {
                server.unopened.remove(&path);
                server.published.remove(&path);
            }
        }
    }

    /// A tab was closed (the editor released): its document is closed on the server.
    fn released(&mut self, id: EntityId, editor: &mut Editor, cx: &mut Context<Self>) {
        self.registered.remove(&id);
        self.editors.retain(|e| e.entity_id() != id);
        close_documents(editor);
        for server in &mut self.servers {
            server.editors.retain(|e| e.entity_id() != id);
        }
        cx.notify();
    }

    /// What the status bar shows about the servers of the active document (`editor`), or of all
    /// documents (those not installed and not installable say nothing).
    pub(in crate::editor::model::lsp::store) fn status(
        &self,
        editor: Option<EntityId>,
    ) -> Option<StatusLine> {
        let summaries: Vec<ServerSummary> = self
            .servers
            .iter()
            .filter(|server| server.status != Status::Unavailable)
            .filter(|server| {
                editor.is_none_or(|id| server.editors.iter().any(|e| e.entity_id() == id))
            })
            .map(|server| ServerSummary {
                name: &server.key.name,
                status: &server.status,
                progress: server.progress.first(),
                message: server.message.as_ref(),
                health: server
                    .health
                    .as_ref()
                    .filter(|status| status.health != Health::Ok),
            })
            .collect();
        status_line(&summaries)
    }

    // --- The servers' popup (part 10.5) ---

    /// The window's servers for the popup, by name.
    pub(crate) fn overview(&self) -> Vec<status::ServerRow> {
        let mut rows: Vec<status::ServerRow> = self
            .servers
            .iter()
            .filter(|server| server.status != Status::Unavailable)
            .map(|server| {
                let state = match &server.status {
                    Status::Starting => status::RowState::Starting,
                    Status::Installing(progress) => status::RowState::Installing(
                        progress.as_ref().and_then(|progress| progress.fraction),
                    ),
                    Status::Running => match (&server.health, server.progress.first()) {
                        (Some(status), _) if status.health != Health::Ok => {
                            status::RowState::Problem(status.clone())
                        }
                        (_, Some(progress)) => status::RowState::Busy {
                            title: progress.title.clone(),
                            message: progress.message.clone(),
                            percentage: progress.percentage,
                        },
                        _ => status::RowState::Running,
                    },
                    Status::Unavailable | Status::NotInstalled => status::RowState::NotInstalled,
                    Status::CannotInstall(reason) => {
                        status::RowState::CannotInstall(install_reason(reason))
                    }
                    Status::InstallFailed(reason) => {
                        status::RowState::InstallFailed(install_reason(reason))
                    }
                    Status::Failed(reason) => status::RowState::Failed(reason.clone()),
                    Status::Stopped => status::RowState::Stopped,
                };
                let log = server
                    .log
                    .clone()
                    .or_else(|| server.handle.as_ref().map(LanguageServer::log));
                status::ServerRow {
                    key: server.key.clone(),
                    extension: self
                        .configs
                        .iter()
                        .find(|config| config.name == server.key.name)
                        .and_then(|config| config.extensions.first().cloned()),
                    documents: server
                        .editors
                        .iter()
                        .filter(|editor| editor.upgrade().is_some())
                        .count(),
                    state,
                    last_error: log.as_ref().and_then(|log| log.last_error()),
                    has_log: log.is_some_and(|log| !log.is_empty()),
                }
            })
            .collect();
        rows.sort_by(|a, b| (&a.key.name, &a.key.root).cmp(&(&b.key.name, &b.key.root)));
        rows
    }

    /// Restart (or Start) from the popup and the notifications: the server starts anew with its
    /// documents; one that is gone (its plugin turned off) is left alone.
    pub(crate) fn restart_key(&mut self, key: &ServerKey, cx: &mut Context<Self>) {
        if self.servers.iter().any(|server| server.key == *key) {
            self.restart_server(key, Vec::new(), cx);
            // The old process's watchers are gone; the new one registers its own.
            self.update_watch(cx);
        }
    }

    /// Stop from the popup: the process ends, its documents lose its problems; the server stays in
    /// the list as stopped (documents opened meanwhile wait for it) until started.
    pub(crate) fn stop_key(&mut self, key: &ServerKey, cx: &mut Context<Self>) {
        let Some(server) = self.servers.iter_mut().find(|server| server.key == *key) else {
            return;
        };
        let id = server.id;
        server.cancel.store(true, Ordering::Relaxed);
        if let Some(handle) = server.handle.take() {
            server.log = Some(handle.log());
            cx.background_spawn(handle.shutdown()).detach();
        }
        // Its events (the exit included) are no longer read.
        server._task = Task::ready(());
        server.status = Status::Stopped;
        server.progress.clear();
        server.message = None;
        server.message_timer = None;
        server.health = None;
        server.notify_task = None;
        let resolved = server.notified.take().map(|_| server.key.name.clone());
        let mut changed: Vec<PathBuf> = server.unopened.drain().map(|(path, _)| path).collect();
        changed.extend(server.published.drain().map(|(path, _)| path));
        server.background.clear();
        server.pulls.clear();
        let editors: Vec<_> = server
            .editors
            .iter()
            .filter_map(WeakEntity::upgrade)
            .collect();
        for editor in editors {
            editor.update(cx, |editor, cx| {
                editor.lsp.retain(|doc| doc.server_id != id);
                editor.diagnostics.clear_owner(id);
                changed.extend(editor.document.path().map(Path::to_path_buf));
                cx.notify();
            });
        }
        changed.sort();
        changed.dedup();
        if !changed.is_empty() {
            cx.emit(DiagnosticsChanged(changed));
        }
        if let Some(server) = resolved {
            cx.emit(LspEvent::Resolved { server });
        }
        self.update_watch(cx);
        cx.notify();
    }

    /// The server's log as text (Show Log), if it ever started.
    pub(crate) fn log_text(&self, key: &ServerKey) -> Option<String> {
        let server = self.servers.iter().find(|server| server.key == *key)?;
        let log = server
            .log
            .clone()
            .or_else(|| server.handle.as_ref().map(LanguageServer::log))?;
        Some(log.text())
    }

    /// Whether the servers of the editor's document have looked at it in peace (part 10.5): each
    /// is running, has loaded its project and has no work in progress. The problems widget claims
    /// a clean file only then — not while a server indexes, nor when it couldn't load the project
    /// and so reports nothing.
    pub fn settled(&self, editor: EntityId) -> bool {
        let mut serving = self
            .servers
            .iter()
            .filter(|server| server.editors.iter().any(|e| e.entity_id() == editor))
            .peekable();
        serving.peek().is_some()
            && serving.all(|server| {
                server.status == Status::Running
                    && server.progress.is_empty()
                    && server
                        .health
                        .as_ref()
                        .is_none_or(|status| status.health == Health::Ok && status.quiescent)
            })
    }

    /// Why the editor's document has no server to ask yet — starting, being installed, not
    /// installable — for a command that needs one; `None` if no server serves it at all.
    pub fn waiting(&self, editor: EntityId) -> Option<String> {
        let serving = || {
            self.servers
                .iter()
                .filter(move |server| server.editors.iter().any(|e| e.entity_id() == editor))
        };
        // The one that is not running is the reason (pyright being installed next to a running
        // ruff).
        let server = serving()
            .find(|server| server.status != Status::Running)
            .or_else(|| serving().next())?;
        let name = &server.key.name;
        Some(match &server.status {
            Status::Starting | Status::Running => tr("The language server is starting…").into(),
            Status::Installing(_) => trf("Installing {0}…", &[name]),
            Status::Unavailable | Status::CannotInstall(_) | Status::NotInstalled => {
                trf("{0} is not installed", &[name])
            }
            Status::InstallFailed(_) => trf("Couldn't install {0}", &[name]),
            Status::Failed(_) | Status::Stopped => trf("{0} stopped", &[name]),
        })
    }
}
