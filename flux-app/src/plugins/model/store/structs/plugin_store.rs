use std::collections::{BTreeSet, HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::SystemTime;

use flux_plugin::api::diagnostics::Diagnostic as ApiDiagnostic;
use flux_plugin::api::settings::SettingStatus;
use flux_plugin::registry::ScanError;
use flux_plugin::runtime::{Instance, PluginMessage};
use futures::channel::mpsc::UnboundedSender;
use gpui::{EntityId, SharedString, Subscription, Task, WeakEntity};

use crate::base::components as ui;
use crate::base::notification_center::{NotificationCenter, NotificationId};
use crate::editor::Editor;
use crate::plugins::api::ToolKey;
use crate::plugins::model::store::{PendingQuestion, PluginState, StatusItem, ToolWindow};

/// The plugins of a window.
pub struct PluginStore {
    /// The window's id among the windows of the process (API 0.5): the plugins' service names
    /// the window's instances by it.
    pub(in crate::plugins::model::store) window_id: u64,
    pub(in crate::plugins::model::store) root: Option<PathBuf>,
    /// The width of the island on the right, shared by the tool windows.
    pub(in crate::plugins::model::store) width: ui::RightIslandWidth,
    pub(in crate::plugins::model::store) plugins: Vec<PluginState>,
    /// Folders that look like plugins but can't be read (a broken manifest).
    pub(in crate::plugins::model::store) scan_errors: Vec<ScanError>,
    /// The running instances, by plugin id.
    pub(in crate::plugins::model::store) instances: HashMap<Arc<str>, Instance>,
    /// Bumped whenever a plugin is started or stopped: a build or an answer that comes back for
    /// an earlier run is dropped.
    pub(in crate::plugins::model::store) generations: HashMap<Arc<str>, u64>,
    pub(in crate::plugins::model::store) tool_windows: Vec<ToolWindow>,
    pub(in crate::plugins::model::store) next_tool: u32,
    /// The tool windows that show the window's own placeholder (stopped, building) rather than
    /// the plugin's view.
    pub(in crate::plugins::model::store) placeholders: HashSet<ToolKey>,
    /// The tool windows on screen: a plugin that starts (again) hears that they are shown.
    pub(in crate::plugins::model::store) visible_tools: HashSet<ToolKey>,
    /// Tabs that don't come back with the project nor stay in a context (`ui.set-restorable`,
    /// API 0.5): (plugin, `<window>/<key>`) — a hidden chat's.
    pub(in crate::plugins::model::store) unrestorable: HashSet<(SharedString, SharedString)>,
    pub(in crate::plugins::model::store) _view_subscriptions: HashMap<ToolKey, Subscription>,
    /// The plugins were found once: a restored tab of a plugin that is off or missing can say so.
    pub(in crate::plugins::model::store) scanned: bool,
    pub(in crate::plugins::model::store) status_items: Vec<StatusItem>,
    /// Commands the plugins grayed out: (plugin, command).
    pub(in crate::plugins::model::store) disabled_commands: HashSet<(Arc<str>, String)>,
    /// The `status` lines the plugins wrote on their settings pages (API 0.3): (plugin, key).
    pub(in crate::plugins::model::store) setting_statuses:
        HashMap<(Arc<str>, String), SettingStatus>,
    pub(in crate::plugins::model::store) messages: UnboundedSender<PluginMessage>,
    /// The window's notification center: the plugins' notifications and the store's own.
    pub(in crate::plugins::model::store) center: Option<WeakEntity<NotificationCenter>>,
    /// The plugins' notifications: (plugin, the plugin's id) → the window's.
    pub(in crate::plugins::model::store) notification_ids: HashMap<(Arc<str>, u64), NotificationId>,
    /// The notification about a plugin's stop, expired when it starts again.
    pub(in crate::plugins::model::store) stop_notifications: HashMap<Arc<str>, NotificationId>,
    /// The documents the plugins hear about.
    pub(in crate::plugins::model::store) editors: HashMap<EntityId, [Subscription; 2]>,
    /// The same documents by the API's id: a command's context reads the active one.
    pub(in crate::plugins::model::store) editor_handles: HashMap<u64, WeakEntity<Editor>>,
    /// The problems the plugins published (part 8.2): by plugin and file (absolute, as published).
    pub(in crate::plugins::model::store) published:
        HashMap<Arc<str>, HashMap<PathBuf, Vec<ApiDiagnostic>>>,
    /// Files whose problems changed since the plugins last heard ([`DIAGNOSTICS_DEBOUNCE`](crate::plugins::model::store::implementations::plugin_store::DIAGNOSTICS_DEBOUNCE)).
    pub(in crate::plugins::model::store) changed_diagnostics: BTreeSet<PathBuf>,
    pub(in crate::plugins::model::store) diagnostics_flush: Option<Task<()>>,
    /// The state of the repositories the plugins last heard of: `git-changed` comes when it
    /// changes.
    pub(in crate::plugins::model::store) git_state: Option<u64>,
    /// Subscriptions to the window's Git and language servers.
    pub(in crate::plugins::model::store) _window_parts: Vec<Subscription>,
    /// The window's Git: a stopped plugin's commit message template goes from it (API 0.3).
    pub(in crate::plugins::model::store) git: Option<WeakEntity<crate::git::GitStore>>,
    /// The document the plugins were last told is active.
    pub(in crate::plugins::model::store) active_editor: Option<u64>,
    /// The component of each plugin under development as it was when it started: a newer one is
    /// reloaded.
    pub(in crate::plugins::model::store) dev_components: HashMap<Arc<str>, Option<SystemTime>>,
    /// The declarative files of each plugin under development (its manifest, queries, grammars,
    /// themes, icon sets) as they were when it started: a change reloads it (stage 8.3).
    pub(in crate::plugins::model::store) dev_files:
        HashMap<Arc<str>, Vec<(String, Option<SystemTime>)>>,
    /// Plugins under development being built.
    pub(in crate::plugins::model::store) building: HashSet<Arc<str>>,
    pub(in crate::plugins::model::store) pending_questions: VecDeque<PendingQuestion>,
    /// The last change of the plugins ([`PluginsChanged`](crate::plugins::model::store::PluginsChanged)) the store has followed.
    pub(in crate::plugins::model::store) seen_changes: u64,
    pub(in crate::plugins::model::store) _pump: Task<()>,
    pub(in crate::plugins::model::store) _dev_watch: Task<()>,
    pub(in crate::plugins::model::store) _changes: Subscription,
}
