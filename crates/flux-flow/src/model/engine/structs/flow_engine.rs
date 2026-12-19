use std::sync::{Arc, Mutex};

use futures::channel::mpsc::UnboundedSender;

use crate::api::HostServices;
use crate::event::TraceEvent;
use crate::model::engine::{ActiveRunsState, EngineConfig, EngineState};
use crate::storage::FlowStorage;

pub(in crate::model::engine) type WakeHook = Arc<dyn Fn() + Send + Sync>;

/// Core automation engine independent of UI and async runtimes.
///
/// All blocking external operations (`AgentRunner`, `PluginToolCaller`, `FluxOpsHost`, `Notifier`)
/// execute strictly outside internal mutexes so concurrent runs and kill-switch cancellation never
/// deadlock or block UI queries.
pub struct FlowEngine {
    pub(in crate::model::engine) storage: FlowStorage,
    pub(in crate::model::engine) host: HostServices,
    pub(in crate::model::engine) config: EngineConfig,
    pub(in crate::model::engine) state: Mutex<EngineState>,
    pub(in crate::model::engine) active_runs: Mutex<ActiveRunsState>,
    pub(in crate::model::engine) trace_subs: Mutex<Vec<UnboundedSender<TraceEvent>>>,
    pub(in crate::model::engine) wake_hook: Mutex<Option<WakeHook>>,
}
