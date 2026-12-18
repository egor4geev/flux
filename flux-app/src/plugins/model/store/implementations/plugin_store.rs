use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use flux_plugin::api::diagnostics::Diagnostic as ApiDiagnostic;
use flux_plugin::api::events::{Event, UiEvent};
use flux_plugin::api::notifications::Progress as ApiProgress;
use flux_plugin::api::settings::SettingStatus;
use flux_plugin::api::types::{CommandContext, CommandSource};
use flux_plugin::api::ui::View;
use flux_plugin::install::{Candidate, CandidateKind};
use flux_plugin::log::{Level, PluginLog};
use flux_plugin::manifest::{NotificationDisplay, ToolWindowLocation};
use flux_plugin::registry::{PluginEntry, PluginSource, ScanError};
use flux_plugin::runtime::{
    HostCall, Instance, InstanceConfig, InstanceRole, MessageKind, PluginMessage,
};
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext as _, Context, Entity, EventEmitter, SharedString, WeakEntity};

use crate::base::components as ui;
use crate::base::notification_center::{
    Display, GroupInfo, NotificationCenter, NotificationGroup, NotificationId,
};
use crate::base::notifications::{Notification, Progress};
use crate::base::{icons, settings};
use crate::editor::{Editor, EditorEvent};
use crate::i18n::{tr, trf};
use crate::plugins::actions::{
    DisablePlugin, RestartPlugin, RunCommand, ShowStopDetails, ToggleToolWindow,
};
use crate::plugins::api::{
    PaletteCommand, PaletteToolWindow, PluginStatus, PluginStoreEvent, ToolKey,
};
use crate::plugins::model::store::{
    CommandOrigin, Follow, PendingQuestion, PluginState, PluginStore, PluginsChanged, StatusItem,
    ToolWindow, bind_plugin_keys, building_view, changes_generation, declarative_files,
    editor_info, follow, path_text, plugin_notification, selections_of, settings_values,
    stopped_view, tab_name, unavailable_view, undeclared,
};
use crate::plugins::view::{Chrome, PluginView, PluginViewEvent};

/// The id of the element of a tool window's placeholder that restarts a stopped plugin.
pub(in crate::plugins::model::store) const RESTART_ELEMENT: &str = "flux.restart";

/// How often the components of the plugins under development are looked at.
const DEV_WATCH: Duration = Duration::from_secs(1);

/// The files whose problems changed are told to the plugins together, this long after the first:
/// a check publishes many files in a burst.
pub(in crate::plugins::model::store) const DIAGNOSTICS_DEBOUNCE: Duration =
    Duration::from_millis(150);

/// The most problems a plugin publishes for one file; the rest are dropped (with a line in its
/// log).
const MAX_PUBLISHED: usize = 5000;

impl EventEmitter<PluginStoreEvent> for PluginStore {}

impl PluginStore {
    /// Finds the plugins and starts the ones that are on. `width` is the right island's, shared
    /// with the plugins' tool windows.
    pub fn new(root: Option<PathBuf>, width: ui::RightIslandWidth, cx: &mut Context<Self>) -> Self {
        let (messages, mut receiver) = unbounded::<PluginMessage>();
        let pump = cx.spawn(async move |this, cx| {
            while let Some(message) = receiver.next().await {
                if this
                    .update(cx, |this, cx| this.handle_message(message, cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        let dev_watch = cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(DEV_WATCH).await;
                if this
                    .update(cx, |this, cx| this.check_dev_components(cx))
                    .is_err()
                {
                    break;
                }
            }
        });
        static NEXT_WINDOW: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let mut store = Self {
            window_id: NEXT_WINDOW.fetch_add(1, std::sync::atomic::Ordering::Relaxed),
            root,
            width,
            plugins: Vec::new(),
            scan_errors: Vec::new(),
            instances: HashMap::new(),
            generations: HashMap::new(),
            tool_windows: Vec::new(),
            next_tool: 0,
            placeholders: HashSet::new(),
            visible_tools: HashSet::new(),
            unrestorable: HashSet::new(),
            _view_subscriptions: HashMap::new(),
            scanned: false,
            status_items: Vec::new(),
            disabled_commands: HashSet::new(),
            setting_statuses: HashMap::new(),
            messages,
            center: None,
            notification_ids: HashMap::new(),
            stop_notifications: HashMap::new(),
            editors: HashMap::new(),
            editor_handles: HashMap::new(),
            published: HashMap::new(),
            changed_diagnostics: BTreeSet::new(),
            diagnostics_flush: None,
            git_state: None,
            _window_parts: Vec::new(),
            git: None,
            active_editor: None,
            dev_components: HashMap::new(),
            dev_files: HashMap::new(),
            building: HashSet::new(),
            pending_questions: VecDeque::new(),
            seen_changes: changes_generation(cx),
            _pump: pump,
            _dev_watch: dev_watch,
            // Other windows and the welcome guide install, remove and turn plugins on and off.
            _changes: cx.observe_global::<PluginsChanged>(Self::follow_changes),
        };
        // The plugins are known at once: a session that starts with the window (a remote session's,
        // its window opened in the background) lists their tools — its agent reads them only when
        // its process starts. They start once the window has made the store and given it its
        // notification center: a build of a plugin under development shows its progress there.
        let (found, _) = store.find(cx);
        let this = cx.weak_entity();
        cx.defer(move |cx| {
            this.update(cx, |store, cx| {
                store.start_found(found, cx);
                store.scanned = true;
                store.show_unavailable_tabs(cx);
            })
            .ok();
        });
        store
    }

    /// Where the store's notifications go (the plugins' and its own): the window's center. Until
    /// it is set, notifications are only logged.
    pub(crate) fn set_notification_center(&mut self, center: WeakEntity<NotificationCenter>) {
        self.center = Some(center);
    }

    /// The window's number among the plugins' instances (`InstanceRole::Window`, the id
    /// `service.windows` gives): the hub of remote work names a session's window by it.
    pub(crate) fn window_id(&self) -> u64 {
        self.window_id
    }

    /// All the plugins: bundled first, then by name.
    pub fn plugins(&self) -> &[PluginState] {
        &self.plugins
    }

    pub fn plugin(&self, id: &str) -> Option<&PluginState> {
        self.plugins.iter().find(|plugin| plugin.id() == id)
    }

    /// Folders that look like plugins but can't be read: a broken manifest.
    pub fn scan_errors(&self) -> &[ScanError] {
        &self.scan_errors
    }

    /// Turns a plugin on (starts it) or off (stops it), and remembers the choice; no restart.
    pub fn set_enabled(&mut self, id: &str, enabled: bool, cx: &mut Context<Self>) {
        settings::set_plugin_enabled(id, enabled, cx);
        let Some(index) = self.index(id) else {
            return;
        };
        if enabled {
            if self.plugins[index].entry.problem.is_none() {
                self.start(id, true, cx);
            }
        } else {
            self.stop(id, cx);
            self.stop_service(id, cx);
            self.remove_contributions(id, cx);
            self.plugins[index].status = PluginStatus::Disabled;
            self.plugins[index]
                .log
                .write(Level::Info, "Turned off by the user");
        }
        self.changed(cx);
        self.announce(cx);
    }

    /// Starts a stopped plugin again (the Restart of its notification, the manager); a plugin
    /// under development is built and read from its folder anew.
    pub fn restart(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(index) = self.index(id) else {
            return;
        };
        if self.plugins[index].entry.problem.is_some() || !settings::plugin_enabled(id, cx) {
            return;
        }
        if self.plugins[index].source() == PluginSource::Dev {
            self.reload_from_disk(id, true, cx);
            return;
        }
        self.start(id, false, cx);
        self.changed(cx);
    }

    /// Rebuilds a plugin under development (cargo) and reloads it; any other plugin restarts.
    pub fn reload(&mut self, id: &str, cx: &mut Context<Self>) {
        match self.plugin(id).map(PluginState::source) {
            Some(PluginSource::Dev) => {
                self.reload_from_disk(id, true, cx);
            }
            Some(_) => self.restart(id, cx),
            None => {}
        }
    }

    /// Rebuilds and reloads every plugin under development.
    pub fn reload_dev_plugins(&mut self, cx: &mut Context<Self>) {
        let dev: Vec<String> = self
            .plugins
            .iter()
            .filter(|plugin| plugin.source() == PluginSource::Dev)
            .map(|plugin| plugin.id().to_string())
            .collect();
        for id in dev {
            self.reload_from_disk(&id, true, cx);
        }
    }

    /// Installs a plugin the user agreed to (after the question about its permissions) and
    /// starts it.
    pub fn install(&mut self, candidate: Candidate, cx: &mut Context<Self>) -> Result<(), String> {
        let folder = (candidate.kind == CandidateKind::Folder).then(|| candidate.path.clone());
        let entry = flux_plugin::install::install(candidate)?;
        let id = entry.id().to_string();
        if let Some(folder) = folder {
            settings::add_dev_plugin(folder, cx);
        }
        settings::set_plugin_enabled(&id, true, cx);
        // An older version of the plugin may be running: it gives way to the new one.
        self.stop(&id, cx);
        self.rescan(cx);
        if self
            .plugin(&id)
            .is_some_and(|plugin| plugin.entry.problem.is_none())
        {
            self.start(&id, true, cx);
        }
        self.changed(cx);
        self.announce(cx);
        Ok(())
    }

    /// Stops and removes an installed plugin, or unlinks one under development.
    pub fn uninstall(&mut self, id: &str, cx: &mut Context<Self>) -> Result<(), String> {
        let Some(index) = self.index(id) else {
            return Err(tr("The plugin is not installed").into());
        };
        let entry = self.plugins[index].entry.clone();
        match entry.source {
            PluginSource::Bundled => {
                return Err(tr("A bundled plugin can't be removed; turn it off instead").into());
            }
            PluginSource::Installed => flux_plugin::install::uninstall(&entry)?,
            PluginSource::Dev => {
                if let Some(dir) = entry.files.dir() {
                    settings::remove_dev_plugin(dir, cx);
                }
            }
        }
        self.stop(id, cx);
        self.stop_service(id, cx);
        self.remove_contributions(id, cx);
        // A bundled or installed plugin with the same id comes back from under it.
        self.rescan(cx);
        self.changed(cx);
        self.announce(cx);
        Ok(())
    }

    /// The plugin's settings changed in Settings: it gets the new values and `settings-changed`.
    pub fn settings_changed(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(state) = self.plugin(id) else {
            return;
        };
        let values = settings_values(&state.entry, cx);
        if state.entry.manifest.service {
            crate::plugins::plugin_services::settings_changed(id, values.clone(), cx);
        }
        if let Some(instance) = self.instances.get(id) {
            instance.set_settings(values);
            instance.send_event(Event::SettingsChanged);
        }
    }

    /// The window's project root changed.
    pub fn set_root(&mut self, root: Option<PathBuf>, cx: &mut Context<Self>) {
        self.root = root.clone();
        let text = root.as_deref().map(path_text);
        for instance in self.instances.values() {
            instance.set_project_root(root.clone());
            instance.send_event(Event::ProjectChanged(text.clone()));
        }
        cx.notify();
    }

    /// Follows a document: its opening, edits, selections, saves and closing become plugin
    /// events.
    pub fn register(&mut self, editor: &Entity<Editor>, cx: &mut Context<Self>) {
        let entity = editor.entity_id();
        if self.editors.contains_key(&entity) {
            return;
        }
        let id = entity.as_u64();
        let events = cx.subscribe(
            editor,
            move |this, editor, event: &EditorEvent, cx| match event {
                EditorEvent::Edited => this.broadcast(Event::EditorChanged(id)),
                EditorEvent::SelectionsChanged => this.broadcast(Event::SelectionChanged(id)),
                EditorEvent::Saved => {
                    // Save As moves the document: the plugins' problems follow its file.
                    this.apply_published(&editor, cx);
                    let info = editor_info(&editor, cx);
                    this.broadcast(Event::EditorSaved(info))
                }
                EditorEvent::SaveFailed(_) => {}
            },
        );
        let release = cx.observe_release(editor, move |this, _, _| {
            this.editors.remove(&entity);
            this.editor_handles.remove(&id);
            if this.active_editor == Some(id) {
                this.active_editor = None;
            }
            this.broadcast(Event::EditorClosed(id));
        });
        self.editors.insert(entity, [events, release]);
        self.editor_handles.insert(id, editor.downgrade());
        // The editor's context menu shows the plugins' items.
        let store = cx.weak_entity();
        editor.update(cx, |editor, _| editor.plugins = Some(store));
        // Problems the plugins published for the file before it was opened.
        self.apply_published(editor, cx);
        let info = editor_info(editor, cx);
        self.broadcast(Event::EditorOpened(info));
    }

    /// The active tab changed: its document, or none.
    pub(crate) fn set_active_editor(&mut self, editor: Option<&Entity<Editor>>, cx: &App) {
        let id = editor.map(|editor| editor.entity_id().as_u64());
        if id == self.active_editor {
            return;
        }
        self.active_editor = id;
        let info = editor.map(|editor| editor_info(editor, cx));
        self.broadcast(Event::ActiveEditorChanged(info));
    }

    /// The window showed or hid a plugin's tool window: the plugin hears of it, once per change.
    /// A tab of a window with tabs is shown while it is the active tab (API 0.5).
    pub(crate) fn tool_window_visibility(&mut self, key: ToolKey, shown: bool) {
        let changed = if shown {
            self.visible_tools.insert(key)
        } else {
            self.visible_tools.remove(&key)
        };
        if !changed {
            return;
        }
        let Some(tool) = self.tool_window(key) else {
            return;
        };
        let window = tool.id.to_string();
        let event = if shown {
            Event::ToolWindowShown(window)
        } else {
            Event::ToolWindowHidden(window)
        };
        let plugin = tool.plugin.clone();
        self.send_to(&plugin, event);
    }

    /// The editor area's active tab changed: the tabs of windows with tabs (API 0.5) come into
    /// sight and go out of it (`tool-window-shown` / `-hidden`); other windows' tabs are shown
    /// while open.
    pub(crate) fn tabs_in_sight(&mut self, tabs: &[(ToolKey, bool)]) {
        for &(key, shown) in tabs {
            if self
                .tool_window(key)
                .is_some_and(|tool| tool.tab_of.is_some())
            {
                self.tool_window_visibility(key, shown);
            }
        }
    }

    /// The plugins have been found once (a window's state waits for its plugins' windows).
    pub fn scanned(&self) -> bool {
        self.scanned
    }

    /// The tool windows of the plugins that are on, in the launchpad's order.
    pub fn tool_windows(&self) -> &[ToolWindow] {
        &self.tool_windows
    }

    pub fn tool_window(&self, key: ToolKey) -> Option<&ToolWindow> {
        self.tool_windows.iter().find(|window| window.key == key)
    }

    /// The status bar items the plugins show.
    pub fn status_items(&self) -> &[StatusItem] {
        &self.status_items
    }

    /// The `status` line a plugin wrote on its settings page (`settings.set-status`); none — the
    /// manifest's text.
    pub fn setting_status(&self, plugin: &str, key: &str) -> Option<&SettingStatus> {
        self.setting_statuses
            .get(&(Arc::from(plugin), key.to_string()))
    }

    /// Sends `Event::AgentsChanged` to every running plugin instance in this window (API 0.7).
    pub(crate) fn broadcast_agents_changed(&self) {
        for instance in self.instances.values() {
            instance.send_event(Event::AgentsChanged);
        }
    }

    /// The running plugins' commands for the palette.
    pub fn palette_commands(&self, cx: &App) -> Vec<PaletteCommand> {
        let mut commands = Vec::new();
        for state in &self.plugins {
            if !self.instances.contains_key(state.id()) {
                continue;
            }
            let manifest = &state.entry.manifest;
            for command in manifest.commands.iter().filter(|command| command.palette) {
                let category = command.category.as_deref().unwrap_or(&manifest.name);
                commands.push(PaletteCommand {
                    action: RunCommand {
                        plugin: state.id().to_string().into(),
                        command: command.id.clone().into(),
                        origin: Some(CommandOrigin::new(CommandSource::Palette)),
                    },
                    category: crate::agents::actions::substitute_agent(state.tr(category), cx),
                    title: crate::agents::actions::substitute_agent(state.tr(&command.title), cx),
                    enabled: !self
                        .disabled_commands
                        .contains(&(Arc::from(state.id()), command.id.clone())),
                });
            }
        }
        commands
    }

    /// The tool windows for the palette (a window with tabs isn't there: the plugin opens them).
    pub fn palette_tool_windows(&self) -> Vec<PaletteToolWindow> {
        self.tool_windows
            .iter()
            .filter(|tool| tool.openable())
            .filter_map(|tool| {
                let state = self.plugin(&tool.plugin)?;
                Some(PaletteToolWindow {
                    action: ToggleToolWindow {
                        plugin: tool.plugin.clone(),
                        window: tool.id.clone(),
                    },
                    category: state.name().to_string(),
                    // A tab in the editor opens (or comes forward); the island's window toggles.
                    title: if tool.in_editor() {
                        trf("Open {0}", &[&tool.title])
                    } else {
                        trf("Toggle {0} Window", &[&tool.title])
                    },
                })
            })
            .collect()
    }

    /// Runs a plugin's command, unless the plugin isn't running or grayed the command out:
    /// `origin` says where from (none — its keys) and what on.
    pub fn run_command(
        &mut self,
        plugin: &str,
        command: &str,
        origin: Option<&CommandOrigin>,
        cx: &mut Context<Self>,
    ) {
        let context = self.command_context(origin, cx);
        let Some(instance) = self.instances.get(plugin) else {
            return;
        };
        let known = self
            .plugin(plugin)
            .is_some_and(|state| state.entry.manifest.command(command).is_some());
        if known
            && !self
                .disabled_commands
                .contains(&(Arc::from(plugin), command.to_string()))
        {
            instance.run_command(command, context);
        }
    }

    /// What a command acts on, as of now: where it was run from, the active document (a tab's
    /// menu activates its tab first) and its selections, the paths of the menu — or the
    /// document's file. The tree's menu acts on its rows, not on a document.
    fn command_context(&self, origin: Option<&CommandOrigin>, cx: &App) -> CommandContext {
        let source = origin.map_or(CommandSource::Keys, |origin| origin.source);
        let editor = match source {
            CommandSource::TreeMenu => None,
            _ => self
                .active_editor
                .and_then(|id| self.editor_handles.get(&id)?.upgrade()),
        };
        let info = editor.as_ref().map(|editor| editor_info(editor, cx));
        let selections = editor
            .as_ref()
            .map(|editor| selections_of(editor.read(cx)))
            .unwrap_or_default();
        let mut paths: Vec<String> = origin
            .map(|origin| origin.paths.iter().map(|path| path_text(path)).collect())
            .unwrap_or_default();
        if paths.is_empty()
            && let Some(path) = info.as_ref().and_then(|info| info.path.clone())
        {
            paths.push(path);
        }
        CommandContext {
            source,
            editor: info,
            selections,
            paths,
            argument: origin.and_then(|origin| origin.argument.clone()),
        }
    }

    /// Whether the plugin runs and hasn't grayed the command out: its menu items show then.
    pub fn command_enabled(&self, plugin: &str, command: &str) -> bool {
        self.instances.contains_key(plugin)
            && !self
                .disabled_commands
                .contains(&(Arc::from(plugin), command.to_string()))
    }

    /// The window's Git and language servers (part 8.2): `git-changed` comes when a repository's
    /// changes, branch, HEAD or operation do (the store notifies far more often), and
    /// `diagnostics-changed` when a server publishes. Called again when the window makes new ones
    /// (another project root).
    pub(crate) fn set_window_parts(
        &mut self,
        git: Entity<crate::git::GitStore>,
        lsp: Entity<crate::editor::lsp::LspStore>,
        cx: &mut Context<Self>,
    ) {
        self.git_state = Some(crate::plugins::calls::git_state(git.read(cx)));
        self.git = Some(git.downgrade());
        self._window_parts = vec![
            cx.observe(&git, |this, git, cx| {
                let state = crate::plugins::calls::git_state(git.read(cx));
                if this.git_state != Some(state) {
                    this.git_state = Some(state);
                    this.broadcast(Event::GitChanged);
                }
            }),
            cx.subscribe(
                &lsp,
                |this, _, event: &crate::editor::lsp::DiagnosticsChanged, cx| {
                    this.diagnostics_changed(event.0.iter().cloned(), cx)
                },
            ),
        ];
    }

    // --- The plugins' problems (part 8.2) ---

    /// A plugin's problems of a file (absolute), replacing those it published before; an empty
    /// list clears them. They go into the file's document now if it is open.
    pub(crate) fn publish_diagnostics(
        &mut self,
        plugin: &str,
        path: PathBuf,
        mut diagnostics: Vec<ApiDiagnostic>,
        cx: &mut Context<Self>,
    ) {
        // A late call of a plugin that has stopped since.
        if !self.instances.contains_key(plugin) {
            return;
        }
        if diagnostics.len() > MAX_PUBLISHED {
            self.log(
                plugin,
                Level::Warn,
                &format!(
                    "diagnostics.publish: {} problems for {}; only the first {MAX_PUBLISHED} are shown",
                    diagnostics.len(),
                    path.display()
                ),
            );
            diagnostics.truncate(MAX_PUBLISHED);
        }
        let files = self.published.entry(Arc::from(plugin)).or_default();
        if diagnostics.is_empty() {
            files.remove(&path);
        } else {
            files.insert(path.clone(), diagnostics);
        }
        let target = crate::editor::navigation::canonical(&path);
        for editor in self.live_editors() {
            let on_path = editor
                .read(cx)
                .document
                .path()
                .is_some_and(|path| crate::editor::navigation::canonical(path) == target);
            if on_path {
                self.apply_plugin_diagnostics(plugin, &editor, cx);
            }
        }
        self.diagnostics_changed([path], cx);
    }

    /// Takes away every problem a plugin published: it asked, or it stopped.
    pub(crate) fn clear_diagnostics(&mut self, plugin: &str, cx: &mut Context<Self>) {
        let Some(files) = self.published.remove(plugin) else {
            return;
        };
        let owner = crate::editor::diagnostics::plugin_owner(plugin);
        for editor in self.live_editors() {
            editor.update(cx, |editor, cx| {
                if editor.diagnostics.iter().any(|d| d.owner == owner) {
                    editor.diagnostics.clear_owner(owner);
                    cx.notify();
                }
            });
        }
        self.diagnostics_changed(files.into_keys(), cx);
    }

    /// The problems the plugins published for files none of `open` (canonical paths) is: the
    /// file and its problems (several plugins' together, each with its source).
    pub(crate) fn published_elsewhere(
        &self,
        open: &[PathBuf],
    ) -> Vec<(PathBuf, Vec<ApiDiagnostic>)> {
        let mut files: Vec<(PathBuf, Vec<ApiDiagnostic>)> = Vec::new();
        for (plugin, published) in &self.published {
            let name = self
                .plugin(plugin)
                .map_or(plugin.to_string(), |state| state.name().to_string());
            for (path, diagnostics) in published {
                if open.contains(&crate::editor::navigation::canonical(path)) {
                    continue;
                }
                let diagnostics = diagnostics.iter().cloned().map(|mut diagnostic| {
                    diagnostic.source.get_or_insert_with(|| name.clone());
                    diagnostic
                });
                match files.iter_mut().find(|(known, _)| known == path) {
                    Some((_, known)) => known.extend(diagnostics),
                    None => files.push((path.clone(), diagnostics.collect())),
                }
            }
        }
        files
    }

    /// The documents the store knows that are still open.
    fn live_editors(&self) -> Vec<Entity<Editor>> {
        self.editor_handles
            .values()
            .filter_map(WeakEntity::upgrade)
            .collect()
    }

    /// Puts every plugin's problems of the document's file into it (and takes away those of a file
    /// it no longer is: Save As).
    fn apply_published(&self, editor: &Entity<Editor>, cx: &mut App) {
        let plugins: Vec<Arc<str>> = self.published.keys().cloned().collect();
        for plugin in plugins {
            self.apply_plugin_diagnostics(&plugin, editor, cx);
        }
    }

    /// Puts a plugin's problems of the document's file into the document under the plugin's owner,
    /// in place of those it had.
    fn apply_plugin_diagnostics(&self, plugin: &str, editor: &Entity<Editor>, cx: &mut App) {
        let owner = crate::editor::diagnostics::plugin_owner(plugin);
        let source = self
            .plugin(plugin)
            .map_or(plugin.to_string(), |state| state.name().to_string());
        let target = editor
            .read(cx)
            .document
            .path()
            .map(crate::editor::navigation::canonical);
        let published = target.and_then(|target| {
            self.published
                .get(plugin)?
                .iter()
                .find(|(path, _)| crate::editor::navigation::canonical(path) == target)
                .map(|(_, diagnostics)| diagnostics.clone())
        });
        editor.update(cx, |editor, cx| {
            let had = editor.diagnostics.iter().any(|d| d.owner == owner);
            match published {
                Some(published) => {
                    let items = crate::plugins::calls::to_editor_diagnostics(
                        editor.document.text(),
                        &published,
                        &source,
                    );
                    editor.diagnostics.set(owner, items);
                }
                None if had => editor.diagnostics.clear_owner(owner),
                None => return,
            }
            cx.notify();
        });
    }

    /// The problems of `paths` changed: the plugins hear of them together, a moment later.
    fn diagnostics_changed(
        &mut self,
        paths: impl IntoIterator<Item = PathBuf>,
        cx: &mut Context<Self>,
    ) {
        if self.instances.is_empty() {
            return;
        }
        self.changed_diagnostics.extend(paths);
        if self.diagnostics_flush.is_some() || self.changed_diagnostics.is_empty() {
            return;
        }
        self.diagnostics_flush = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DIAGNOSTICS_DEBOUNCE).await;
            this.update(cx, |this, _| {
                this.diagnostics_flush = None;
                let paths: Vec<String> = std::mem::take(&mut this.changed_diagnostics)
                    .iter()
                    .map(|path| path_text(path))
                    .collect();
                if !paths.is_empty() {
                    this.broadcast(Event::DiagnosticsChanged(paths));
                }
            })
            .ok();
        }));
    }

    /// Delivers an event to one plugin, if it runs.
    pub(crate) fn send_to(&self, plugin: &str, event: Event) {
        if let Some(instance) = self.instances.get(plugin) {
            instance.send_event(event);
        }
    }

    /// Why a stopped plugin stopped: the line and the whole story.
    pub fn stop_reason(&self, id: &str) -> Option<(SharedString, SharedString)> {
        match &self.plugin(id)?.status {
            PluginStatus::Stopped { error, details } => Some((error.clone(), details.clone())),
            _ => None,
        }
    }

    // --- Starting and stopping ---

    fn index(&self, id: &str) -> Option<usize> {
        self.plugins.iter().position(|plugin| plugin.id() == id)
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        self.refresh_contributions(cx);
        cx.emit(PluginStoreEvent::Changed);
        cx.notify();
    }

    /// The plugins whose declarative contributions are in place: turned on and able to run (a
    /// plugin with code adds them whether its instance runs or stopped).
    fn contributing(&self) -> Vec<Arc<PluginEntry>> {
        self.plugins
            .iter()
            .filter(|plugin| {
                !matches!(
                    plugin.status,
                    PluginStatus::Disabled | PluginStatus::Unavailable(_)
                )
            })
            .map(|plugin| plugin.entry.clone())
            .collect()
    }

    /// Puts the languages, servers, themes and icons of the turned-on plugins in place (stage
    /// 8.3); what couldn't be read goes into the plugin's log.
    fn refresh_contributions(&mut self, cx: &mut Context<Self>) {
        let plugins = self.contributing();
        for (id, problem) in crate::base::contributions::refresh(&plugins, cx) {
            if let Some(plugin) = self.plugins.iter().find(|plugin| plugin.id() == id) {
                plugin.log.write(Level::Warn, &problem);
            }
        }
    }

    fn bump_generation(&mut self, id: &str) -> u64 {
        let generation = self.generations.entry(Arc::from(id)).or_default();
        *generation += 1;
        *generation
    }

    fn generation(&self, id: &str) -> u64 {
        self.generations.get(id).copied().unwrap_or_default()
    }

    /// Finds the plugins again (an install, a removal): new ones are added and started if on,
    /// gone ones stopped and removed, changed ones take their new manifest. Returns the plugins
    /// that changed (a new version): a running one still runs the old one.
    fn rescan(&mut self, cx: &mut Context<Self>) -> Vec<String> {
        let (found, changed) = self.find(cx);
        self.start_found(found, cx);
        changed
    }

    /// Starts the new plugins [`Self::find`] found on.
    fn start_found(&mut self, found: Vec<String>, cx: &mut Context<Self>) {
        for id in found {
            self.start(&id, true, cx);
        }
        self.changed(cx);
    }

    /// The plugins on disk, without starting any: new ones are added (`Starting` if on), gone ones
    /// stopped and removed, changed ones take their new manifest. Returns the new ones to start and
    /// those that changed.
    fn find(&mut self, cx: &mut Context<Self>) -> (Vec<String>, Vec<String>) {
        let dev = settings::dev_plugins(cx);
        let scan = flux_plugin::registry::scan(crate::plugins::bundled::plugins(), &dev);
        self.scan_errors = scan.errors;
        let found: HashSet<String> = scan
            .plugins
            .iter()
            .map(|entry| entry.id().to_string())
            .collect();
        let gone: Vec<String> = self
            .plugins
            .iter()
            .map(|plugin| plugin.id().to_string())
            .filter(|id| !found.contains(id))
            .collect();
        for id in &gone {
            self.stop(id, cx);
            self.stop_service(id, cx);
            self.remove_contributions(id, cx);
            icons::unregister_plugin_files(id);
        }
        let mut old: HashMap<String, PluginState> = std::mem::take(&mut self.plugins)
            .into_iter()
            .map(|state| (state.id().to_string(), state))
            .collect();
        let mut to_start = Vec::new();
        let mut changed = Vec::new();
        for entry in scan.plugins {
            let id = entry.id().to_string();
            icons::register_plugin_files(&id, entry.files.clone());
            let state = match old.remove(&id) {
                Some(mut state) => {
                    let replaced = state.entry.source != entry.source
                        || state.entry.manifest != entry.manifest
                        || state.entry.files.dir() != entry.files.dir();
                    if replaced {
                        changed.push(id.clone());
                        state.entry = Arc::new(entry);
                        if let Some(problem) = &state.entry.problem {
                            state.status = PluginStatus::Unavailable(problem.clone().into());
                        }
                    }
                    state
                }
                None => {
                    let enabled = settings::plugin_enabled(&id, cx);
                    let status = match &entry.problem {
                        Some(problem) => PluginStatus::Unavailable(problem.clone().into()),
                        None if !enabled => PluginStatus::Disabled,
                        None => {
                            to_start.push(id.clone());
                            PluginStatus::Starting
                        }
                    };
                    PluginState {
                        log: PluginLog::open(&id),
                        entry: Arc::new(entry),
                        status,
                    }
                }
            };
            self.plugins.push(state);
        }
        (to_start, changed)
    }

    /// Tells the other windows' stores that the plugins changed (this store installed, removed or
    /// turned one on or off): they find them again. The store itself is up to date already.
    fn announce(&mut self, cx: &mut Context<Self>) {
        let changes = cx.default_global::<PluginsChanged>();
        changes.generation += 1;
        self.seen_changes = changes.generation;
    }

    /// Another window or the welcome guide installed, removed or turned plugins on or off (part
    /// 10.7; until then a window learned of it only when it opened again): the store finds the
    /// plugins again — new ones start, gone ones stop, a new version replaces the running one —
    /// and turns each one on or off as the settings say now.
    fn follow_changes(&mut self, cx: &mut Context<Self>) {
        let generation = changes_generation(cx);
        if generation == self.seen_changes {
            return;
        }
        self.seen_changes = generation;
        let replaced = self.rescan(cx);
        let plugins: Vec<(String, PluginStatus, bool)> = self
            .plugins
            .iter()
            .map(|plugin| {
                let id = plugin.id().to_string();
                (id, plugin.status.clone(), plugin.entry.problem.is_none())
            })
            .collect();
        for (id, status, runnable) in plugins {
            let enabled = settings::plugin_enabled(&id, cx);
            match follow(&status, enabled, runnable, replaced.contains(&id)) {
                Follow::Keep => {}
                Follow::Start => self.start(&id, true, cx),
                Follow::TurnOff => {
                    self.stop(&id, cx);
                    self.stop_service(&id, cx);
                    self.remove_contributions(&id, cx);
                    if let Some(index) = self.index(&id) {
                        self.plugins[index].status = PluginStatus::Disabled;
                    }
                }
            }
        }
        self.changed(cx);
    }

    /// Starts a plugin (stopping its running instance first): registers its notification group,
    /// makes its tool windows and binds its keys; a plugin under development with a cargo project
    /// is built first when `build`.
    fn start(&mut self, id: &str, build: bool, cx: &mut Context<Self>) {
        let Some(index) = self.index(id) else {
            return;
        };
        self.stop(id, cx);
        self.bump_generation(id);
        let entry = self.plugins[index].entry.clone();
        self.plugins[index].status = PluginStatus::Starting;
        self.register_group(index, cx);
        self.sync_tool_windows(id, cx);
        self.bind_keys(index, cx);
        if let Some(previous) = self.stop_notifications.remove(id) {
            self.with_center(cx, |center, cx| center.expire(previous, cx));
        }
        let cargo = entry.source == PluginSource::Dev
            && entry
                .files
                .dir()
                .is_some_and(flux_plugin::dev::is_cargo_project);
        if build && cargo {
            self.build_then_launch(id, cx);
        } else {
            self.launch(id, cx);
        }
        cx.notify();
    }

    /// Starts the plugin's instance; a plugin without code just runs.
    fn launch(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(index) = self.index(id) else {
            return;
        };
        let state = &self.plugins[index];
        let entry = state.entry.clone();
        if entry.source == PluginSource::Dev {
            self.dev_files
                .insert(Arc::from(id), declarative_files(&entry));
        }
        if entry.manifest.wasm.is_none() {
            self.plugins[index].status = PluginStatus::Running;
            return self.changed(cx);
        }
        let key: Arc<str> = Arc::from(id);
        if entry.source == PluginSource::Dev {
            self.dev_components
                .insert(key.clone(), flux_plugin::dev::component_mtime(&entry));
        }
        self.start_service(&entry, index, cx);
        let config = InstanceConfig {
            role: InstanceRole::Window(self.window_id),
            project_root: self.root.clone(),
            language: crate::i18n::lang_code().to_string(),
            settings: settings_values(&entry, cx),
            messages: self.messages.clone(),
            log: state.log.clone(),
            entry,
        };
        self.instances.insert(key, Instance::start(config));
        self.show_placeholders(id, None, cx);
    }

    /// Stops the plugin's instance, if it runs, and takes its status bar items away; its tool
    /// windows stay (a restart or a reload keeps them open).
    fn stop(&mut self, id: &str, cx: &mut Context<Self>) {
        self.bump_generation(id);
        self.building.remove(id);
        if let Some(instance) = self.instances.remove(id) {
            instance.stop();
            cx.emit(PluginStoreEvent::PluginStopped(Arc::from(id)));
            crate::plugins::tools::store_plugin_stopped(cx.entity_id(), id, cx);
        }
        self.clear_diagnostics(id, cx);
        self.forget_window_state(id, cx);
        let before = self.status_items.len();
        self.status_items.retain(|item| item.plugin != id);
        self.disabled_commands.retain(|(plugin, _)| &**plugin != id);
        if self.status_items.len() != before {
            cx.notify();
        }
    }

    /// What a stopped plugin set in the window goes (API 0.3): its settings page's status lines,
    /// its commit message template.
    fn forget_window_state(&mut self, plugin: &str, cx: &mut Context<Self>) {
        // The marks of its windows and tabs (a restarted plugin sets them again).
        for tool in self
            .tool_windows
            .iter_mut()
            .filter(|tool| tool.plugin == plugin)
        {
            if tool.badge.take().is_some() {
                cx.notify();
            }
        }
        let before = self.setting_statuses.len();
        self.setting_statuses
            .retain(|(owner, _), _| &**owner != plugin);
        if self.setting_statuses.len() != before {
            cx.notify();
        }
        if let Some(git) = self.git.as_ref().and_then(WeakEntity::upgrade) {
            git.update(cx, |git, cx| git.set_commit_template(plugin, None, cx));
        }
    }

    /// The plugin is off or gone: its tool windows and status bar items go.
    fn remove_contributions(&mut self, id: &str, cx: &mut Context<Self>) {
        let gone: Vec<ToolKey> = self
            .tool_windows
            .iter()
            .filter(|tool| tool.plugin == id)
            .map(|tool| tool.key)
            .collect();
        for key in &gone {
            self._view_subscriptions.remove(key);
            self.placeholders.remove(key);
            self.visible_tools.remove(key);
        }
        self.tool_windows.retain(|tool| tool.plugin != id);
        self.status_items.retain(|item| item.plugin != id);
        self.dev_components.remove(id);
        self.dev_files.remove(id);
        cx.notify();
    }

    /// Re-reads a plugin under development from its folder (the manifest may have changed) and
    /// starts it again, built first when `build`.
    fn reload_from_disk(&mut self, id: &str, build: bool, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.index(id) else {
            return false;
        };
        if !settings::plugin_enabled(id, cx) {
            return false;
        }
        let Some(dir) = self.plugins[index].entry.files.dir().map(Path::to_path_buf) else {
            self.start(id, false, cx);
            self.changed(cx);
            return true;
        };
        let loaded = match flux_plugin::registry::load_dir(&dir, PluginSource::Dev) {
            Ok(entry) if entry.id() == id => {
                icons::register_plugin_files(id, entry.files.clone());
                self.plugins[index].entry = Arc::new(entry);
                self.start(id, build, cx);
                true
            }
            Ok(entry) => {
                // The folder now holds another plugin: the list is read again.
                self.plugins[index]
                    .log
                    .write(Level::Warn, &format!("The folder now holds {}", entry.id()));
                self.stop(id, cx);
                self.rescan(cx);
                false
            }
            Err(error) => {
                let entry = self.plugins[index].entry.clone();
                self.stop(id, cx);
                // Record the current mtimes so `check_dev_components` waits for a real edit
                // instead of reload-looping every tick while the plugin stays Stopped.
                let key: Arc<str> = Arc::from(id);
                self.dev_components
                    .insert(key.clone(), flux_plugin::dev::component_mtime(&entry));
                self.dev_files.insert(key, declarative_files(&entry));
                self.plugins[index].status = PluginStatus::Stopped {
                    error: error.clone().into(),
                    details: SharedString::default(),
                };
                self.plugins[index].log.write(Level::Error, &error);
                self.show_placeholders(id, Some(&error), cx);
                false
            }
        };
        self.changed(cx);
        loaded
    }

    /// Builds a plugin under development in the background, then starts it.
    fn build_then_launch(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(index) = self.index(id) else {
            return;
        };
        let state = &self.plugins[index];
        let Some(dir) = state.entry.files.dir().map(Path::to_path_buf) else {
            return self.launch(id, cx);
        };
        let key: Arc<str> = Arc::from(id);
        self.building.insert(key.clone());
        // Only a component newer than this one (the author's own build) reloads the plugin: a
        // failed build doesn't fall back to the old one by itself.
        self.dev_components
            .insert(key.clone(), flux_plugin::dev::component_mtime(&state.entry));
        let log = state.log.clone();
        let name = state.name().to_string();
        let progress = self.post(
            Notification::info(trf("Building «{0}»…", &[&name]))
                .progress(Progress::Indeterminate)
                .group(NotificationGroup::Plugins),
            cx,
        );
        self.show_building(id, cx);
        let generation = self.generation(id);
        let build = cx.background_spawn(async move { flux_plugin::dev::build(&dir, &log) });
        cx.spawn(async move |this, cx| {
            let result = build.await;
            this.update(cx, |this, cx| {
                if let Some(progress) = progress {
                    this.with_center(cx, |center, cx| center.remove(progress, cx));
                }
                if this.generation(&key) != generation {
                    return;
                }
                this.building.remove(&key);
                this.build_finished(&key, result, cx);
            })
            .ok();
        })
        .detach();
    }

    fn build_finished(&mut self, id: &str, result: Result<(), String>, cx: &mut Context<Self>) {
        let Some(index) = self.index(id) else {
            return;
        };
        match result {
            Ok(()) => {
                // The build may have changed the manifest's component (its first build).
                if let Some(dir) = self.plugins[index].entry.files.dir().map(Path::to_path_buf)
                    && let Ok(entry) = flux_plugin::registry::load_dir(&dir, PluginSource::Dev)
                    && entry.id() == id
                {
                    self.plugins[index].entry = Arc::new(entry);
                }
                self.launch(id, cx);
            }
            Err(output) => {
                // The compiler's first error says the most; the whole output is in Details.
                let error: SharedString = output
                    .lines()
                    .map(str::trim)
                    .find(|line| line.starts_with("error"))
                    .map_or_else(|| tr("The build failed").to_string(), str::to_string)
                    .into();
                self.plugins[index].status = PluginStatus::Stopped {
                    error: error.clone(),
                    details: output.into(),
                };
                self.show_placeholders(id, Some(&error), cx);
                self.report_stop(id, true, cx);
            }
        }
        self.changed(cx);
    }

    /// Looks at the components of the running plugins under development: a newer one (the
    /// author built it) is reloaded.
    fn check_dev_components(&mut self, cx: &mut Context<Self>) {
        let watched = self.plugins.iter().filter(|plugin| {
            plugin.source() == PluginSource::Dev
                && !self.building.contains(plugin.id())
                && matches!(
                    plugin.status,
                    PluginStatus::Running | PluginStatus::Stopped { .. }
                )
        });
        let changed: Vec<(String, &'static str)> = watched
            .filter_map(|plugin| {
                let now = flux_plugin::dev::component_mtime(&plugin.entry);
                let component = now.is_some()
                    && self
                        .dev_components
                        .get(plugin.id())
                        .is_none_or(|known| *known != now);
                // A query, a theme or the manifest edited: the plugin is read again (stage 8.3).
                let files = self
                    .dev_files
                    .get(plugin.id())
                    .is_some_and(|known| *known != declarative_files(&plugin.entry));
                let why = match (component, files) {
                    (true, _) => "The component changed: reloading",
                    (false, true) => "Its files changed: reloading",
                    (false, false) => return None,
                };
                Some((plugin.id().to_string(), why))
            })
            .collect();
        for (id, why) in changed {
            let Some(index) = self.index(&id) else {
                continue;
            };
            let name = self.plugins[index].name().to_string();
            self.plugins[index].log.write(Level::Info, why);
            if self.reload_from_disk(&id, false, cx) {
                self.post(
                    Notification::success(trf("Plugin «{0}» reloaded", &[&name]))
                        .group(NotificationGroup::Plugins),
                    cx,
                );
            }
        }
    }

    // --- Contributions ---

    /// The plugin's notification group, with its name and default display.
    fn register_group(&mut self, index: usize, cx: &mut Context<Self>) {
        let state = &self.plugins[index];
        let default_display = match state.entry.manifest.notifications {
            NotificationDisplay::Balloon => Display::Balloon,
            NotificationDisplay::Sticky => Display::StickyBalloon,
            NotificationDisplay::Log => Display::LogOnly,
            NotificationDisplay::Hidden => Display::Hidden,
        };
        crate::base::notification_center::register_group(
            GroupInfo {
                group: NotificationGroup::Plugin(state.id().to_string().into()),
                title: state.name().to_string().into(),
                default_display,
            },
            cx,
        );
    }

    /// Makes the tool windows the manifest declares (keeping those that exist: a reload keeps an
    /// open window open) and drops the ones it no longer has. The open tabs of a window with tabs
    /// stay while it has them.
    fn sync_tool_windows(&mut self, id: &str, cx: &mut Context<Self>) {
        let Some(index) = self.index(id) else {
            return;
        };
        let entry = self.plugins[index].entry.clone();
        let manifest = &entry.manifest;
        // A window gone from the manifest, or moved between the islands and the editor (a plugin
        // under development), goes; a moved one comes back as new.
        let gone: Vec<ToolKey> = self
            .tool_windows
            .iter()
            .filter(|tool| {
                tool.plugin == id
                    && match &tool.tab_of {
                        Some(window) => manifest.tool_window(window).is_none_or(|spec| {
                            !spec.tabs || spec.location != ToolWindowLocation::Editor
                        }),
                        None => manifest.tool_window(&tool.id).is_none_or(|spec| {
                            spec.location != tool.location || spec.tabs != tool.tabs
                        }),
                    }
            })
            .map(|tool| tool.key)
            .collect();
        for key in &gone {
            self._view_subscriptions.remove(key);
            self.placeholders.remove(key);
            self.visible_tools.remove(key);
        }
        self.tool_windows.retain(|tool| !gone.contains(&tool.key));
        for spec in &manifest.tool_windows {
            let title: SharedString =
                crate::agents::actions::substitute_agent(self.plugins[index].tr(&spec.title), cx)
                    .into();
            let icon = spec
                .icon
                .as_deref()
                .map(|icon| icons::plugin_asset(id, icon));
            // The tabs of a window with tabs wear its icon (restored ones didn't know it).
            for tab in self.tool_windows.iter_mut().filter(|tool| {
                tool.plugin == id && tool.tab_of.as_ref().is_some_and(|w| *w == spec.id)
            }) {
                tab.icon = icon.clone();
            }
            if let Some(tool) = self
                .tool_windows
                .iter_mut()
                .find(|tool| tool.plugin == id && tool.id == spec.id)
            {
                tool.title = title;
                tool.icon = icon;
                continue;
            }
            self.add_tool_window(
                id,
                spec.id.clone().into(),
                title,
                icon,
                spec.location,
                spec.tabs,
                None,
                cx,
            );
        }
        // The launchpad's order: the plugins' order, then the manifest's; a tab — its window's.
        let tools = std::mem::take(&mut self.tool_windows);
        let order = |tool: &ToolWindow| {
            let plugin = self.index(&tool.plugin).unwrap_or(usize::MAX);
            let id = tool.tab_of.as_ref().unwrap_or(&tool.id);
            let window = self
                .plugin(&tool.plugin)
                .and_then(|state| {
                    state
                        .entry
                        .manifest
                        .tool_windows
                        .iter()
                        .position(|spec| spec.id == *id)
                })
                .unwrap_or(usize::MAX);
            (plugin, window)
        };
        let mut keyed: Vec<((usize, usize), ToolWindow)> =
            tools.into_iter().map(|tool| (order(&tool), tool)).collect();
        keyed.sort_by_key(|(order, _)| *order);
        self.tool_windows = keyed.into_iter().map(|(_, tool)| tool).collect();
    }

    /// Makes a tool window with its view; returns its key.
    #[allow(clippy::too_many_arguments)]
    fn add_tool_window(
        &mut self,
        plugin: &str,
        window: SharedString,
        title: SharedString,
        icon: Option<SharedString>,
        location: ToolWindowLocation,
        tabs: bool,
        tab_of: Option<SharedString>,
        cx: &mut Context<Self>,
    ) -> ToolKey {
        let key = ToolKey(self.next_tool);
        self.next_tool += 1;
        let plugin: SharedString = plugin.to_string().into();
        let width = self.width.clone();
        let chrome = match location {
            ToolWindowLocation::Island => Chrome::Island,
            ToolWindowLocation::Left => Chrome::Left,
            ToolWindowLocation::Editor => Chrome::Tab,
            ToolWindowLocation::Dialog => Chrome::Dialog,
            ToolWindowLocation::Settings => Chrome::Settings,
        };
        // API 0.5's events of a window (Esc in a field as `cancelled`) go to a plugin that knows
        // them.
        let hears_cancel = self
            .plugins
            .iter()
            .find(|state| state.id() == plugin.as_ref())
            .is_some_and(|state| {
                !matches!(state.entry.manifest.api.as_str(), "0.2" | "0.3" | "0.4")
            });
        let view = cx.new(|cx| {
            let mut view = PluginView::new(
                plugin.clone(),
                window.clone(),
                title.clone(),
                width,
                chrome,
                cx,
            );
            view.set_hears_cancel(hears_cancel);
            view
        });
        let subscription = cx.subscribe(&view, move |this, _, event, cx| {
            this.on_view_event(key, event, cx)
        });
        self._view_subscriptions.insert(key, subscription);
        self.tool_windows.push(ToolWindow {
            key,
            plugin,
            id: window,
            title,
            icon,
            location,
            tabs,
            tab_of,
            badge: None,
            view,
        });
        key
    }

    /// The tab comes back with the project and stays in a context: not one the plugin keeps out
    /// (`ui.set-restorable`, API 0.5).
    pub fn restorable(&self, tool: &ToolWindow) -> bool {
        !self
            .unrestorable
            .contains(&(tool.plugin.clone(), tool.id.clone()))
    }

    // --- Tabs of a window (API 0.5) ---

    /// `ui.open-tab`: the tab `<window>/<key>` of a window with tabs, made (titled `title`, the
    /// window's title when empty) or retitled; the window opens it, or brings it forward.
    fn open_tab(
        &mut self,
        plugin: &str,
        window: &str,
        key: &str,
        title: &str,
        focus: bool,
        cx: &mut Context<Self>,
    ) {
        let Some(parent) = self
            .tool_windows
            .iter()
            .find(|tool| tool.plugin == plugin && tool.id == window && tool.tabs)
        else {
            return self.log(plugin, Level::Warn, &undeclared("tool window", window));
        };
        let title: SharedString = match title.trim() {
            "" => parent.title.clone(),
            title => title.to_string().into(),
        };
        let icon = parent.icon.clone();
        let name = tab_name(window, key);
        let tab = match self.tool_key(plugin, &name) {
            Some(tab) => {
                self.retitle(tab, title, cx);
                tab
            }
            None => self.add_tool_window(
                plugin,
                name.into(),
                title,
                icon,
                ToolWindowLocation::Editor,
                false,
                Some(window.to_string().into()),
                cx,
            ),
        };
        cx.emit(PluginStoreEvent::OpenTab { key: tab, focus });
        cx.notify();
    }

    /// A tab the project's state kept (`<window>/<key>` of a plugin, with its title): its window
    /// again, empty until the plugin fills it as it comes into sight — or saying the plugin is off
    /// or missing. `None` — not a tab's name.
    pub(crate) fn restore_tab(
        &mut self,
        plugin: &str,
        name: &str,
        title: &str,
        cx: &mut Context<Self>,
    ) -> Option<ToolKey> {
        let (window, key) = name.split_once('/')?;
        if window.is_empty() || key.is_empty() {
            return None;
        }
        if let Some(tab) = self.tool_key(plugin, name) {
            return Some(tab);
        }
        let icon = self
            .tool_windows
            .iter()
            .find(|tool| tool.plugin == plugin && tool.id == window)
            .and_then(|tool| tool.icon.clone());
        let tab = self.add_tool_window(
            plugin,
            name.to_string().into(),
            title.to_string().into(),
            icon,
            ToolWindowLocation::Editor,
            false,
            Some(window.to_string().into()),
            cx,
        );
        if self.scanned {
            self.show_unavailable_tabs(cx);
        }
        Some(tab)
    }

    /// The tabs of plugins that are off or missing say so (a restored tab whose plugin didn't
    /// start); a plugin that starts fills them.
    fn show_unavailable_tabs(&mut self, cx: &mut Context<Self>) {
        let waiting: Vec<(ToolKey, SharedString)> = self
            .tool_windows
            .iter()
            .filter(|tool| tool.tab_of.is_some() && !self.placeholders.contains(&tool.key))
            .filter(|tool| {
                !self.instances.contains_key(tool.plugin.as_ref())
                    && !self.building.contains(tool.plugin.as_ref())
            })
            .map(|tool| (tool.key, tool.plugin.clone()))
            .collect();
        for (key, plugin) in waiting {
            let view = match self.plugin(&plugin) {
                None => unavailable_view(trf("Plugin «{0}» isn't installed", &[&plugin]), None),
                Some(state) => match &state.status {
                    PluginStatus::Disabled => unavailable_view(
                        trf("Plugin «{0}» is off", &[&state.name()]),
                        Some(tr("Turn it on in Settings → Plugins").to_string()),
                    ),
                    PluginStatus::Unavailable(reason) => unavailable_view(
                        trf("Plugin «{0}» can't run", &[&state.name()]),
                        Some(reason.to_string()),
                    ),
                    // Starting, or stopped: its own placeholder comes.
                    _ => continue,
                },
            };
            if let Some(tool) = self.tool_window(key) {
                tool.view.update(cx, |tool, cx| tool.set_view(view, cx));
                self.placeholders.insert(key);
            }
        }
    }

    /// The window closed a tab of a window with tabs (the user, `ui.hide`, the plugin going): it
    /// goes, and the plugin hears `tab-closed`.
    pub(crate) fn tab_closed(&mut self, key: ToolKey, cx: &mut Context<Self>) {
        let Some(index) = self
            .tool_windows
            .iter()
            .position(|tool| tool.key == key && tool.tab_of.is_some())
        else {
            return;
        };
        let tool = self.tool_windows.remove(index);
        self._view_subscriptions.remove(&key);
        self.placeholders.remove(&key);
        self.visible_tools.remove(&key);
        self.send_to(&tool.plugin, Event::TabClosed(tool.id.to_string()));
        cx.notify();
    }

    /// The open tabs of a plugin's window with tabs.
    fn tabs_of(&self, plugin: &str, window: &str) -> Vec<ToolKey> {
        self.tool_windows
            .iter()
            .filter(|tool| {
                tool.plugin == plugin && tool.tab_of.as_ref().is_some_and(|w| w == window)
            })
            .map(|tool| tool.key)
            .collect()
    }

    /// A window's title, in its header or on its tab.
    fn retitle(&mut self, key: ToolKey, title: SharedString, cx: &mut Context<Self>) {
        if let Some(tool) = self.tool_windows.iter_mut().find(|tool| tool.key == key) {
            tool.title = title.clone();
            tool.view.update(cx, |view, cx| view.set_title(title, cx));
        }
        cx.notify();
    }

    fn on_view_event(&mut self, key: ToolKey, event: &PluginViewEvent, cx: &mut Context<Self>) {
        match event {
            PluginViewEvent::Input(input) => {
                let Some(tool) = self.tool_window(key) else {
                    return;
                };
                let plugin = tool.plugin.clone();
                if self.placeholders.contains(&key) {
                    if input.element == RESTART_ELEMENT && input.event == UiEvent::Clicked {
                        self.restart(&plugin, cx);
                    }
                    return;
                }
                self.send_to(&plugin, Event::Ui(input.clone()));
            }
            PluginViewEvent::Hide => cx.emit(PluginStoreEvent::HideToolWindow(key)),
        }
    }

    /// The tool windows of a plugin that isn't running show why (a stopped plugin offers a
    /// restart); `None` — they wait for the plugin's own view.
    fn show_placeholders(&mut self, id: &str, stopped: Option<&str>, cx: &mut Context<Self>) {
        let name = self.plugin(id).map(|state| state.name().to_string());
        for tool in &self.tool_windows {
            if tool.plugin != id {
                continue;
            }
            match (stopped, &name) {
                (Some(error), Some(name)) => {
                    let view = stopped_view(name, error);
                    tool.view.update(cx, |view_, cx| view_.set_view(view, cx));
                    self.placeholders.insert(tool.key);
                }
                _ => {
                    if self.placeholders.remove(&tool.key) {
                        tool.view.update(cx, |view, cx| {
                            view.set_view(
                                View {
                                    elements: Vec::new(),
                                },
                                cx,
                            )
                        });
                    }
                }
            }
        }
    }

    /// The tool windows of a plugin being built say so.
    fn show_building(&mut self, id: &str, cx: &mut Context<Self>) {
        for tool in &self.tool_windows {
            if tool.plugin == id {
                tool.view
                    .update(cx, |view, cx| view.set_view(building_view(), cx));
                self.placeholders.insert(tool.key);
            }
        }
    }

    /// Binds the keys of the plugin's commands and tool windows, once per window's lifetime.
    fn bind_keys(&mut self, index: usize, cx: &mut Context<Self>) {
        let state = &self.plugins[index];
        let plugin: SharedString = state.id().to_string().into();
        let log = state.log.clone();
        let manifest = state.entry.manifest.clone();
        for command in &manifest.commands {
            if let Some(keys) = &command.keys {
                let action = RunCommand {
                    plugin: plugin.clone(),
                    command: command.id.clone().into(),
                    origin: None,
                };
                let what = format!("command \"{}\"", command.id);
                bind_plugin_keys(keys, action, &what, &log, cx);
            }
        }
        // A window with tabs has no keys: the plugin opens its tabs; nor has a dialog or a block
        // of the Settings page (API 0.5).
        for window in manifest.tool_windows.iter().filter(|window| {
            !window.tabs
                && !matches!(
                    window.location,
                    ToolWindowLocation::Dialog | ToolWindowLocation::Settings
                )
        }) {
            if let Some(keys) = &window.keys {
                let action = ToggleToolWindow {
                    plugin: plugin.clone(),
                    window: window.id.clone().into(),
                };
                let what = format!("tool window \"{}\"", window.id);
                bind_plugin_keys(keys, action, &what, &log, cx);
            }
        }
    }

    // --- Messages of the instances ---

    fn handle_message(&mut self, message: PluginMessage, cx: &mut Context<Self>) {
        let plugin = message.plugin;
        // A message of an instance that was stopped since (a reload): it has nobody to talk to.
        if !self.instances.contains_key(&plugin) {
            return;
        }
        match message.kind {
            MessageKind::Started => {
                if let Some(index) = self.index(&plugin) {
                    self.plugins[index].status = PluginStatus::Running;
                    // A window on screen while the plugin (re)started: it fills it now (TODO
                    // searches only while its window is shown).
                    let shown: Vec<String> = self
                        .tool_windows
                        .iter()
                        .filter(|tool| {
                            tool.plugin == *plugin && self.visible_tools.contains(&tool.key)
                        })
                        .map(|tool| tool.id.to_string())
                        .collect();
                    for window in shown {
                        self.send_to(&plugin, Event::ToolWindowShown(window));
                    }
                    self.changed(cx);
                }
            }
            MessageKind::Logged => cx.notify(),
            MessageKind::Stopped { error, details } => {
                self.instances.remove(&plugin);
                cx.emit(PluginStoreEvent::PluginStopped(plugin.clone()));
                crate::plugins::tools::store_plugin_stopped(cx.entity_id(), &plugin, cx);
                self.clear_diagnostics(&plugin, cx);
                self.bump_generation(&plugin);
                self.status_items.retain(|item| item.plugin != *plugin);
                self.forget_window_state(&plugin, cx);
                let Some(index) = self.index(&plugin) else {
                    return;
                };
                self.plugins[index].status = PluginStatus::Stopped {
                    error: error.clone().into(),
                    details: details.into(),
                };
                self.show_placeholders(&plugin, Some(&error), cx);
                self.report_stop(&plugin, false, cx);
                self.changed(cx);
            }
            MessageKind::Call(call) => self.handle_store_call(plugin, call, cx),
        }
    }

    /// Carries out a call about the store's own state; the rest goes to the window.
    fn handle_store_call(&mut self, plugin: Arc<str>, call: HostCall, cx: &mut Context<Self>) {
        match call {
            HostCall::Notify { id, notification } => {
                let notification = plugin_notification(&plugin, &notification);
                if let Some(center_id) = self.post(notification, cx) {
                    self.notification_ids.insert((plugin, id), center_id);
                }
            }
            HostCall::UpdateNotification { id, notification } => {
                let Some(&center_id) = self.notification_ids.get(&(plugin.clone(), id)) else {
                    return;
                };
                let new = plugin_notification(&plugin, &notification);
                self.with_center(cx, |center, cx| {
                    center.update(
                        center_id,
                        |notification| {
                            let progress = notification.progress;
                            *notification = new;
                            notification.progress = progress;
                        },
                        cx,
                    )
                });
            }
            HostCall::SetProgress { id, progress } => {
                let Some(&center_id) = self.notification_ids.get(&(plugin, id)) else {
                    return;
                };
                let progress = progress.map(|progress| match progress {
                    ApiProgress::Indeterminate => Progress::Indeterminate,
                    ApiProgress::Fraction(fraction) => Progress::Fraction(fraction.clamp(0., 1.)),
                });
                self.with_center(cx, |center, cx| {
                    center.set_progress(center_id, progress, cx)
                });
            }
            HostCall::ExpireNotification { id } => {
                let Some(&center_id) = self.notification_ids.get(&(plugin, id)) else {
                    return;
                };
                self.with_center(cx, |center, cx| center.expire(center_id, cx));
            }
            HostCall::RemoveNotification { id } => {
                let Some(center_id) = self.notification_ids.remove(&(plugin, id)) else {
                    return;
                };
                self.with_center(cx, |center, cx| center.remove(center_id, cx));
            }
            HostCall::SetCommandEnabled { command, enabled } => {
                let key = (plugin, command);
                if enabled {
                    self.disabled_commands.remove(&key);
                } else {
                    self.disabled_commands.insert(key);
                }
            }
            HostCall::SetStatusItem { id, item } => self.set_status_item(&plugin, id, item, cx),
            HostCall::SetSetting { key, value } => {
                crate::plugins::settings::set_from_plugin(self, &plugin, &key, value, cx)
            }
            HostCall::SetSettingStatus { key, status } => {
                match status {
                    Some(status) => self.setting_statuses.insert((plugin, key), status),
                    None => self.setting_statuses.remove(&(plugin, key)),
                };
                cx.notify();
            }
            HostCall::SetView { window, view } => {
                let Some(tool) = self
                    .tool_windows
                    .iter()
                    .find(|tool| tool.plugin == *plugin && tool.id == window)
                else {
                    return self.unknown_window(&plugin, &window);
                };
                self.placeholders.remove(&tool.key);
                tool.view.update(cx, |tool, cx| tool.set_view(view, cx));
            }
            HostCall::ShowToolWindow { window } | HostCall::HideToolWindow { window }
                if self.tool_key(&plugin, &window).is_none() =>
            {
                self.unknown_window(&plugin, &window)
            }
            // A window with tabs isn't shown itself: `ui.open-tab` opens its tabs; hiding it closes
            // them all.
            HostCall::ShowToolWindow { window } if self.is_tabbed(&plugin, &window) => self.log(
                &plugin,
                Level::Warn,
                &format!("ui.show: \"{window}\" has tabs — ui.open-tab opens them"),
            ),
            HostCall::HideToolWindow { window } if self.is_tabbed(&plugin, &window) => {
                for key in self.tabs_of(&plugin, &window) {
                    cx.emit(PluginStoreEvent::HideToolWindow(key));
                }
            }
            // A block of the Settings page is shown by the page (API 0.5).
            HostCall::ShowToolWindow { window } | HostCall::HideToolWindow { window }
                if self.in_settings(&plugin, &window) =>
            {
                self.log(
                    &plugin,
                    Level::Warn,
                    &format!(
                        "ui.show / ui.hide: \"{window}\" is a block of the plugin's settings page — the page shows it"
                    ),
                )
            }
            HostCall::ShowToolWindow { window } => {
                if let Some(key) = self.tool_key(&plugin, &window) {
                    cx.emit(PluginStoreEvent::ShowToolWindow(key));
                }
            }
            HostCall::HideToolWindow { window } => {
                if let Some(key) = self.tool_key(&plugin, &window) {
                    cx.emit(PluginStoreEvent::HideToolWindow(key));
                }
            }
            // TODO(10.3 H1): the tab's title of a window in the editor; the header's here.
            HostCall::SetToolWindowTitle { window, title } => {
                let Some(state) = self.plugin(&plugin) else {
                    return;
                };
                // Empty: the manifest's title (a tab — its window's).
                let declared = window
                    .split_once('/')
                    .map_or(&*window, |(tabbed, _)| tabbed);
                let title: SharedString = match title.trim() {
                    "" => state
                        .entry
                        .manifest
                        .tool_windows
                        .iter()
                        .find(|tool| tool.id == declared)
                        .map(|tool| crate::agents::actions::substitute_agent(state.tr(&tool.title), cx))
                        .unwrap_or_default()
                        .into(),
                    title => title.to_string().into(),
                };
                match self.tool_key(&plugin, &window) {
                    Some(key) => self.retitle(key, title, cx),
                    None => self.unknown_window(&plugin, &window),
                }
            }
            HostCall::UpdateConversation {
                window,
                element,
                changes,
            } => {
                let Some(tool) = self
                    .tool_windows
                    .iter()
                    .find(|tool| tool.plugin == *plugin && tool.id == window)
                else {
                    return self.unknown_window(&plugin, &window);
                };
                tool.view.update(cx, |tool, cx| {
                    tool.update_conversation(&element, changes, cx)
                });
            }
            HostCall::ConversationTranscript {
                window,
                element,
                items,
            } => {
                let Some(tool) = self
                    .tool_windows
                    .iter()
                    .find(|tool| tool.plugin == *plugin && tool.id == window)
                else {
                    return self.unknown_window(&plugin, &window);
                };
                tool.view.update(cx, |tool, cx| {
                    tool.conversation_transcript(&element, items, cx)
                });
            }
            HostCall::ConversationTranscriptClear {
                window,
                element,
                messages,
            } => {
                let Some(tool) = self
                    .tool_windows
                    .iter()
                    .find(|tool| tool.plugin == *plugin && tool.id == window)
                else {
                    return self.unknown_window(&plugin, &window);
                };
                tool.view.update(cx, |tool, cx| {
                    tool.conversation_transcript_clear(&element, &messages, cx)
                });
            }
            HostCall::OpenTab {
                window,
                key,
                title,
                focus,
            } => self.open_tab(&plugin, &window, &key, &title, focus, cx),
            HostCall::SetRestorable { window, restorable } => {
                let tab = (SharedString::from(plugin.to_string()), SharedString::from(window));
                match restorable {
                    true => self.unrestorable.remove(&tab),
                    false => self.unrestorable.insert(tab),
                };
            }
            HostCall::SetBadge { window, badge } => {
                let badge = badge
                    .map(|badge| badge.trim().to_string())
                    .filter(|badge| !badge.is_empty());
                match self
                    .tool_windows
                    .iter_mut()
                    .find(|tool| tool.plugin == *plugin && tool.id == window)
                {
                    Some(tool) => {
                        tool.badge = badge.map(SharedString::from);
                        cx.notify();
                    }
                    None => self.unknown_window(&plugin, &window),
                }
            }
            HostCall::ToolRespond {
                call,
                output,
                images,
            } => crate::plugins::tools::respond(self, &plugin, call, output, images, cx),
            HostCall::ToolConfirm { call, card } => {
                crate::plugins::tools::confirm(self, &plugin, call, card, cx)
            }
            HostCall::HelperProgress { helper, progress } => {
                crate::plugins::plugin_services::helper_progress(self, &plugin, &helper, progress, cx)
            }
            HostCall::Claude { call, reply } => crate::agents::hub::handle(&plugin, call, reply, cx),
            HostCall::Agents { call, reply } => crate::agents::hub::handle_agents(call, reply, cx),
            HostCall::Automation { call, reply } => {
                crate::flows::service::handle_plugin_call(&plugin, call, reply, cx)
            }
            HostCall::ProjectWindow { project, reply } => {
                crate::plugins::tasks::project_window(&project, reply, cx)
            }
            call @ (HostCall::Ask { .. }
            | HostCall::AskText { .. }
            | HostCall::AskForm { .. }
            | HostCall::PickFiles { .. }
            | HostCall::OpenPicker { .. }
            | HostCall::UpdatePicker { .. }
            | HostCall::ClosePicker { .. }
            | HostCall::FocusElement { .. }
            | HostCall::Editor { .. }
            | HostCall::Window { .. }) => cx.emit(PluginStoreEvent::Call { plugin, call }),
        }
    }

    /// A call about a window the store doesn't have: an undeclared one is the plugin's mistake;
    /// a tab that isn't open (closed a moment ago) is nothing to warn about.
    fn unknown_window(&self, plugin: &str, window: &str) {
        match window.split_once('/') {
            Some(_) => self.log(
                plugin,
                Level::Debug,
                &format!("The tab \"{window}\" isn't open"),
            ),
            None => self.log(plugin, Level::Warn, &undeclared("tool window", window)),
        }
    }

    /// The plugin's window is a block of its Settings page (`location = "settings"`).
    fn in_settings(&self, plugin: &str, window: &str) -> bool {
        self.tool_windows
            .iter()
            .any(|tool| tool.plugin == plugin && tool.id == window && tool.in_settings())
    }

    /// The plugin's window has tabs (`tabs = true`).
    fn is_tabbed(&self, plugin: &str, window: &str) -> bool {
        self.tool_windows
            .iter()
            .any(|tool| tool.plugin == plugin && tool.id == window && tool.tabs)
    }

    fn tool_key(&self, plugin: &str, window: &str) -> Option<ToolKey> {
        self.tool_windows
            .iter()
            .find(|tool| tool.plugin == plugin && tool.id == window)
            .map(|tool| tool.key)
    }

    fn set_status_item(
        &mut self,
        plugin: &str,
        id: String,
        item: Option<flux_plugin::api::status_bar::StatusItem>,
        cx: &mut Context<Self>,
    ) {
        let Some(state) = self.plugin(plugin) else {
            return;
        };
        if !state
            .entry
            .manifest
            .status_items
            .iter()
            .any(|spec| spec.id == id)
        {
            return self.log(plugin, Level::Warn, &undeclared("status item", &id));
        }
        self.status_items
            .retain(|item| !(item.plugin == plugin && item.id == id));
        if let Some(item) = item {
            self.status_items.push(StatusItem {
                plugin: plugin.to_string().into(),
                id: id.into(),
                text: item.text.into(),
                tooltip: item.tooltip.map(Into::into),
                command: item.command.map(|command| RunCommand {
                    plugin: plugin.to_string().into(),
                    command: command.into(),
                    origin: Some(CommandOrigin::new(CommandSource::StatusBar)),
                }),
            });
        }
        // The plugins' order, then the manifest's.
        let rank = |item: &StatusItem, store: &Self| {
            let plugin = store.index(&item.plugin).unwrap_or(usize::MAX);
            let order = store
                .plugin(&item.plugin)
                .and_then(|state| {
                    state
                        .entry
                        .manifest
                        .status_items
                        .iter()
                        .position(|spec| spec.id == item.id)
                })
                .unwrap_or(usize::MAX);
            (plugin, order)
        };
        let mut items: Vec<((usize, usize), StatusItem)> = std::mem::take(&mut self.status_items)
            .into_iter()
            .map(|item| (rank(&item, self), item))
            .collect();
        items.sort_by_key(|(rank, _)| *rank);
        self.status_items = items.into_iter().map(|(_, item)| item).collect();
        cx.notify();
    }

    /// A line in a plugin's log.
    pub(in crate::plugins::model::store) fn log(&self, plugin: &str, level: Level, text: &str) {
        if let Some(state) = self.plugin(plugin) {
            state.log.write(level, text);
        }
    }

    /// A line in the plugin's log, for the modules that carry out its calls.
    pub(crate) fn log_line(&self, plugin: &str, level: Level, text: &str) {
        self.log(plugin, level, text);
    }

    // --- The plugins' services (API 0.5, `crate::plugins::plugin_services`) ---

    /// The window starts a plugin with `service = true`: its service starts with it, unless it
    /// runs this version already.
    fn start_service(&self, entry: &Arc<PluginEntry>, index: usize, cx: &mut Context<Self>) {
        if entry.manifest.service {
            let settings = settings_values(entry, cx);
            let log = self.plugins[index].log.clone();
            crate::plugins::plugin_services::window_started(entry, &log, settings, cx);
        }
    }

    /// The plugin is turned off or removed: its service stops too.
    fn stop_service(&self, id: &str, cx: &mut Context<Self>) {
        crate::plugins::plugin_services::stop(id, cx);
    }

    /// A call of the plugin's service the window carries out: its notifications (the service
    /// numbers them apart from the window's instance), its settings page's `status` lines, a
    /// helper's download, opening a link, copying text.
    pub(crate) fn service_call(
        &mut self,
        plugin: Arc<str>,
        call: HostCall,
        cx: &mut Context<Self>,
    ) {
        self.handle_store_call(plugin, call, cx);
    }

    /// A notification of the services' owner (a service stopped) in this window.
    pub(crate) fn notify_for_service(
        &mut self,
        notification: Notification,
        cx: &mut Context<Self>,
    ) {
        self.post(notification, cx);
    }

    /// The window's notification center, for the modules that show a plugin's progress.
    pub(crate) fn notification_center(&self) -> Option<Entity<NotificationCenter>> {
        self.center.as_ref().and_then(WeakEntity::upgrade)
    }

    /// Delivers an event to every running plugin.
    fn broadcast(&self, event: Event) {
        for instance in self.instances.values() {
            instance.send_event(event.clone());
        }
    }

    // --- Notifications ---

    fn with_center(
        &self,
        cx: &mut Context<Self>,
        f: impl FnOnce(&mut NotificationCenter, &mut Context<NotificationCenter>),
    ) {
        if let Some(center) = self.center.as_ref().and_then(WeakEntity::upgrade) {
            center.update(cx, f);
        }
    }

    /// Posts a notification to the window's center.
    fn post(&self, notification: Notification, cx: &mut Context<Self>) -> Option<NotificationId> {
        let center = self.center.as_ref().and_then(WeakEntity::upgrade)?;
        Some(center.update(cx, |center, cx| center.notify(notification, cx)))
    }

    /// Tells the user a plugin stopped (or its build failed), with Restart, Disable and Details.
    fn report_stop(&mut self, id: &str, build: bool, cx: &mut Context<Self>) {
        let Some(state) = self.plugin(id) else {
            return;
        };
        let PluginStatus::Stopped { error, .. } = &state.status else {
            return;
        };
        let name = state.name().to_string();
        let title = if build {
            trf("Couldn't build plugin «{0}»", &[&name])
        } else {
            trf("Plugin «{0}» stopped", &[&name])
        };
        let plugin: SharedString = id.to_string().into();
        let notification = Notification::error(title)
            .body(error.clone())
            .group(NotificationGroup::Plugins)
            .action(tr("Restart"), RestartPlugin(plugin.clone()))
            .action(tr("Disable"), DisablePlugin(plugin.clone()))
            .action(tr("Details"), ShowStopDetails(plugin));
        if let Some(previous) = self.stop_notifications.remove(id) {
            self.with_center(cx, |center, cx| center.expire(previous, cx));
        }
        if let Some(posted) = self.post(notification, cx) {
            self.stop_notifications.insert(Arc::from(id), posted);
        }
    }

    // --- Questions ---

    pub(in crate::plugins::model::store) fn has_pending_question(&self) -> bool {
        !self.pending_questions.is_empty()
    }

    /// A question that waits for the overlay window (a dialog or a popup of the user's is open).
    pub(crate) fn queue_question(&mut self, question: PendingQuestion) {
        self.pending_questions.push_back(question);
    }

    /// A dialog window waits to be shown: its plugin hid it before its turn came.
    pub(crate) fn forget_pending_dialog(&mut self, key: ToolKey) -> bool {
        let before = self.pending_questions.len();
        self.pending_questions.retain(
            |question| !matches!(question, PendingQuestion::Dialog(waiting) if *waiting == key),
        );
        self.pending_questions.len() != before
    }
}
