//! Flow storage, engine startup, serialized edits and shutdown.

use std::path::PathBuf;
use std::sync::Arc;

use flux_flow::{
    EngineConfig, EngineSnapshot, FlowEngine, FlowService, FlowStorage, RunLogEntry, TraceEvent,
    TriggerSubscription,
};
use futures::StreamExt;
use futures::channel::mpsc::{UnboundedReceiver, UnboundedSender};

use crate::flows::model::service::FlowMutation;
use crate::flows::services::host::{FlowHostMirrors, HostUiCommand, build_host_services};

/// The running service, initial state, recent runs, subscriptions and live trace stream.
type StartedService = (
    FlowService,
    EngineSnapshot,
    Vec<RunLogEntry>,
    Vec<TriggerSubscription>,
    UnboundedReceiver<TraceEvent>,
);

/// Open storage and start the engine on the background executor.
pub(in crate::flows) fn start_service(
    bg_dir: PathBuf,
    bg_mirrors: FlowHostMirrors,
    ui_tx: UnboundedSender<HostUiCommand>,
    max_cached_runs: usize,
) -> Result<StartedService, String> {
    let storage = FlowStorage::new(bg_dir.clone());
    let host = build_host_services(bg_dir, bg_mirrors, ui_tx);
    let engine = Arc::new(FlowEngine::open(storage, host, EngineConfig::default())?);
    let trace_rx = engine.subscribe_trace();
    let snapshot = engine.snapshot();
    let subs = engine.active_trigger_subscriptions();
    let runs = engine.run_log(max_cached_runs).unwrap_or_default();
    let service = FlowService::start(engine)?;
    Ok::<_, String>((service, snapshot, runs, subs, trace_rx))
}

/// Dismiss an entry and read the updated snapshot on the background executor.
pub(in crate::flows) fn dismiss_digest(
    engine: Arc<FlowEngine>,
    digest_id: String,
) -> EngineSnapshot {
    engine.dismiss_digest_entry(&digest_id);
    engine.snapshot()
}

/// A queued edit's sequence number and the state to apply on success or failure.
type MutationReply = (
    u64,
    Result<(EngineSnapshot, Vec<TriggerSubscription>), (String, EngineSnapshot)>,
);

/// Apply edits in order on one background worker and return snapshots to the model.
pub(in crate::flows) async fn run_mutations(
    engine: Arc<FlowEngine>,
    mut mut_rx: UnboundedReceiver<(u64, FlowMutation)>,
    res_tx: UnboundedSender<MutationReply>,
) {
    while let Some((seq, op)) = mut_rx.next().await {
        let res = match op {
            FlowMutation::Save(flow) => engine.save_flow(*flow),
            FlowMutation::Delete(flow_id) => engine.delete_flow(&flow_id),
            FlowMutation::SetEnabled(flow_id, enabled) => {
                engine.set_flow_enabled(&flow_id, enabled)
            }
            FlowMutation::SetProjectGroups(groups) => engine.set_project_groups(groups),
        };
        let outcome = match res {
            Ok(()) => Ok((engine.snapshot(), engine.active_trigger_subscriptions())),
            Err(err) => Err((err, engine.snapshot())),
        };
        if res_tx.unbounded_send((seq, outcome)).is_err() {
            break;
        }
    }
}

/// Read the scenario override when the app thread synchronizes the host mirrors.
#[cfg(feature = "scenario")]
pub(in crate::flows) fn fake_agent_enabled() -> bool {
    std::env::var("FLUX_FLOW_FAKE_AGENT").as_deref() == Ok("1")
}

/// Start the shutdown thread from the app's quit handler.
pub(in crate::flows) fn drop_service(service: FlowService) {
    // Drop FlowService off the UI thread so quit never stalls.
    std::thread::Builder::new()
        .name("flux-flow-quit".into())
        .spawn(move || drop(service))
        .ok();
}

// --- Helpers & conversions ---

pub(in crate::flows) fn flows_storage_dir() -> PathBuf {
    if let Some(dir) = std::env::var_os("FLUX_FLOWS_DIR") {
        return PathBuf::from(dir);
    }
    #[cfg(feature = "scenario")]
    if std::env::var_os("FLUX_SCENARIO").is_some() {
        return std::env::temp_dir().join(format!("flux-scenario-flows-{}", std::process::id()));
    }
    let home = flux_platform::paths::home().unwrap_or_else(std::env::temp_dir);
    flux_platform::paths::support_dir_in(&home).join("flows")
}
