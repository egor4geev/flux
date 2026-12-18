use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::Arc;

use flux_flow::{
    DryRunReport, EngineSnapshot, FlowId, FlowService, RunId, RunIoSnapshot, RunLogEntry,
};
use flux_plugin::registry::PluginEntry;
use futures::channel::mpsc::UnboundedSender;
use gpui::{Entity, Subscription, Task, WeakEntity};

use crate::agents::session::ClaudeSession;
use crate::flows::host::FlowHostMirrors;
use crate::flows::model::service::{ActiveAgentRun, FlowMutation, LiveFlowTrace, PrivateApproval};
use crate::plugins::PluginStore;

/// Global GPUI entity representing the live state of `flux-flow`.
pub(crate) struct FlowsModel {
    pub(in crate::flows::model::service) service: Option<FlowService>,
    pub(in crate::flows::model::service) mirrors: FlowHostMirrors,
    pub(in crate::flows::model::service) snapshot: EngineSnapshot,
    pub(in crate::flows::model::service) recent_runs: Vec<RunLogEntry>,
    pub(in crate::flows::model::service) dry_runs: HashMap<FlowId, DryRunReport>,
    pub(in crate::flows::model::service) dry_run_busy: HashSet<FlowId>,
    pub(in crate::flows::model::service) live_traces: HashMap<FlowId, LiveFlowTrace>,
    pub(in crate::flows::model::service) run_io_cache: VecDeque<RunIoSnapshot>,
    pub(in crate::flows::model::service) last_error: Option<String>,
    pub(in crate::flows::model::service) ready: bool,
    /// Monotonic counter of optimistically applied mutations (`save_flow` / `delete_flow` / `set_flow_enabled`).
    pub(in crate::flows::model::service) mutation_gen: u64,
    /// Highest mutation generation acknowledged back from the background engine worker.
    pub(in crate::flows::model::service) applied_mutation_gen: u64,
    pub(in crate::flows::model::service) mutation_tx: Option<UnboundedSender<(u64, FlowMutation)>>,
    pub(in crate::flows::model::service) _mutation_pump: Option<Task<()>>,
    /// Window-independent weak handles to all active `PluginStore`s + cached enabled plugin entries.
    pub(in crate::flows::model::service) plugin_stores: Vec<WeakEntity<PluginStore>>,
    pub(in crate::flows::model::service) plugin_entries: Vec<Arc<PluginEntry>>,
    pub(in crate::flows::model::service) plugin_entries_gen: u64,
    /// Live flow-owned `ClaudeSession`s keyed by `(agent_id, session_id)` for reuse & reaping.
    pub(in crate::flows::model::service) live_sessions:
        HashMap<(String, String), Entity<ClaudeSession>>,
    /// Shut-down (zero OS child process) transcripts kept bounded for "Chat ↗" inspection.
    pub(in crate::flows::model::service) completed_sessions:
        VecDeque<((String, String), Entity<ClaudeSession>)>,
    /// Currently executing agent turns keyed by `RunId`.
    pub(in crate::flows::model::service) active_agent_runs: HashMap<RunId, ActiveAgentRun>,
    /// Private runs' pending approvals by id (API 0.9): the plugin each goes to, and whether it
    /// got it.
    pub(in crate::flows::model::service) private_approvals: HashMap<String, PrivateApproval>,
    /// Bumped whenever a plugin's targets for the pickers change (API 0.9).
    pub(in crate::flows::model::service) targets_gen: u64,
    pub(in crate::flows::model::service) _targets_pump: Task<()>,
    pub(in crate::flows::model::service) _ui_pump: Task<()>,
    pub(in crate::flows::model::service) _trace_pump: Option<Task<()>>,
    pub(in crate::flows::model::service) _startup: Option<Task<()>>,
    pub(in crate::flows::model::service) _observers: Vec<Subscription>,
    pub(in crate::flows::model::service) _quit: Subscription,
}
