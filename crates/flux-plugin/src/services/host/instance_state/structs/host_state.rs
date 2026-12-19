use std::collections::HashSet;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::AtomicBool;
use std::time::Duration;

use futures::channel::mpsc::UnboundedSender;
use serde_json::{Map, Value};

use crate::log::PluginLog;
use crate::registry::PluginEntry;
use crate::runtime::{EventSender, InstanceRole, PluginMessage};
use crate::services::host::{LogSignal, http, process, server, tasks, timers};

/// What the API's functions need: the plugin, its window's channel, its settings and storage.
pub(crate) struct HostState {
    pub id: Arc<str>,
    pub entry: Arc<PluginEntry>,
    /// A window's instance or the plugin's service (API 0.5).
    pub role: InstanceRole,
    pub language: String,
    pub root: Option<PathBuf>,
    pub settings: Map<String, Value>,
    pub messages: UnboundedSender<PluginMessage>,
    pub log: PluginLog,
    pub signal: Arc<LogSignal>,
    /// The last id given to a notification or a question.
    pub next_id: u64,
    /// The storage file's content, read on first use.
    pub storage: Option<Map<String, Value>>,
    pub data_dir: PathBuf,
    /// Set when the instance is stopped: a search in progress gives up.
    pub cancel: Arc<AtomicBool>,
    /// Posts events into the plugin's own queue: the background work of requests, the server,
    /// programs and timers.
    pub events: EventSender,
    /// How long the current call has waited — for a response, a program, the window: not the
    /// plugin's own time, so it doesn't count toward the time limit. The runtime resets it when a
    /// call begins.
    pub waited: Duration,
    /// The plugin's started requests (`http.start`).
    pub requests: http::Requests,
    /// The plugin's server.
    pub server: server::Server,
    /// The plugin's started programs.
    pub processes: process::Processes,
    pub timers: timers::Timers,
    /// The calls of Claude's tools in progress (API 0.5): `tool-called` adds one, `tool-cancelled`
    /// and the answer remove it.
    pub tool_calls: HashSet<u64>,
    /// The paths `process.helper` gave (API 0.5): `run` and `spawn` take exactly these without the
    /// `processes` permission.
    pub helpers: HashSet<String>,
    /// The instance watches Claude's sessions (API 0.6, `claude-remote.watch`): its place among
    /// the watchers, left when the store is gone.
    pub watching: Option<crate::claude_remote::Watch>,
    /// The instance answers queries for tasks (API 0.6, `task-source = true`): its place among
    /// the sources.
    pub task_source: Option<tasks::Source>,
    /// The instance watches automation events (API 0.8, `automation.watch`).
    pub watching_automations: Option<crate::automation::Watch>,
    /// The instance listens to active trigger subscriptions (API 0.8, `[[triggers]]`).
    pub _trigger_listener: Option<crate::automation::TriggerListener>,
    /// The targets the instance offers to the pickers (API 0.9, `automation.set-targets`).
    pub offered_targets: Option<crate::automation::OfferedTargets>,
}
