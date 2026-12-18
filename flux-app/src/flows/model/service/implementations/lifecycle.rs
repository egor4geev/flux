use std::collections::{HashMap, HashSet, VecDeque};
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::Sender;

use flux_flow::{EngineConfig, FlowEngine, FlowService, FlowStorage};
use flux_plugin::automation::{self as plugin_auto, AutomationCall, AutomationReply};
use futures::StreamExt;
use futures::channel::mpsc::unbounded;
use gpui::{App, AppContext as _, Context, Entity};

use crate::agents::{LatestLimits, ReadyAgents};
use crate::base::region_guard;
use crate::base::settings::Settings;
use crate::flows::host::{FlowHostMirrors, HostUiCommand, build_host_services};
use crate::flows::model::service::{FlowsModel, GlobalFlows, MAX_CACHED_RUNS};
use crate::plugins::{PluginStore, PluginStoreEvent};

// --- Public module entry points ---

/// Initializes the app-wide [`FlowsModel`] entity and launches `flux-flow` in the background.
pub(crate) fn init(cx: &mut App) {
    let model = cx.new(|cx: &mut Context<FlowsModel>| {
        let storage_dir = flows_storage_dir();
        let mirrors = FlowHostMirrors::new();
        let (ui_tx, mut ui_rx) = unbounded::<HostUiCommand>();

        let ui_pump = cx.spawn(async move |this, cx| {
            while let Some(cmd) = ui_rx.next().await {
                if this
                    .update(cx, |this, cx| this.handle_ui_command(cmd, cx))
                    .is_err()
                {
                    break;
                }
            }
        });

        let mut observers = vec![
            cx.observe_global::<Settings>(|this, cx| this.sync_all_mirrors(true, cx)),
            cx.observe_global::<ReadyAgents>(|this, cx| this.sync_all_mirrors(true, cx)),
            cx.observe_global::<LatestLimits>(|this, cx| this.sync_all_mirrors(true, cx)),
        ];
        if let Some(guard) = region_guard::global(cx) {
            observers.push(cx.observe(&guard, |this, _, cx| this.sync_all_mirrors(true, cx)));
        }

        let quit = cx.on_app_quit(|this, cx| {
            this.shutdown_on_quit(cx);
            async {}
        });

        let mut target_changes = plugin_auto::subscribe_targets();
        let targets_pump = cx.spawn(async move |this, cx| {
            while target_changes.next().await.is_some() {
                let alive = this
                    .update(cx, |this, cx| {
                        this.targets_gen = this.targets_gen.wrapping_add(1);
                        cx.notify();
                    })
                    .is_ok();
                if !alive {
                    break;
                }
            }
        });

        let mut model = FlowsModel {
            service: None,
            mirrors: mirrors.clone(),
            snapshot: FlowsModel::empty_snapshot(),
            recent_runs: Vec::new(),
            dry_runs: HashMap::new(),
            dry_run_busy: HashSet::new(),
            live_traces: HashMap::new(),
            run_io_cache: VecDeque::new(),
            last_error: None,
            ready: false,
            mutation_gen: 0,
            applied_mutation_gen: 0,
            mutation_tx: None,
            _mutation_pump: None,
            plugin_stores: Vec::new(),
            plugin_entries: Vec::new(),
            plugin_entries_gen: 0,
            live_sessions: HashMap::new(),
            completed_sessions: VecDeque::new(),
            active_agent_runs: HashMap::new(),
            private_approvals: HashMap::new(),
            targets_gen: 0,
            _targets_pump: targets_pump,
            _ui_pump: ui_pump,
            _trace_pump: None,
            _startup: None,
            _observers: observers,
            _quit: quit,
        };
        model.sync_all_mirrors(false, cx);

        let bg_dir = storage_dir.clone();
        let bg_mirrors = mirrors;
        let start_task = cx.background_spawn(async move {
            let storage = FlowStorage::new(bg_dir.clone());
            let host = build_host_services(bg_dir, bg_mirrors, ui_tx);
            let engine = Arc::new(FlowEngine::open(storage, host, EngineConfig::default())?);
            let trace_rx = engine.subscribe_trace();
            let snapshot = engine.snapshot();
            let subs = engine.active_trigger_subscriptions();
            let runs = engine.run_log(MAX_CACHED_RUNS).unwrap_or_default();
            let service = FlowService::start(engine)?;
            Ok::<_, String>((service, snapshot, runs, subs, trace_rx))
        });

        model._startup = Some(cx.spawn(async move |this, cx| {
            let outcome = start_task.await;
            let _ = this.update(cx, |this, cx| match outcome {
                Ok((service, snapshot, runs, subs, trace_rx)) => {
                    this.attach_service(service, snapshot, runs, subs, trace_rx, cx);
                }
                Err(err) => {
                    log::error!("Failed to start flux-flow service: {err}");
                    this.last_error = Some(err);
                    cx.notify();
                }
            });
        }));

        model
    });

    cx.set_global(GlobalFlows(model.clone()));

    // Keep tool_writes mirror and cached plugin entries fresh as PluginStores load/reload plugins
    // without touching `cx.windows()` (which skips the active window during GPUI event dispatch).
    cx.observe_new(
        move |_: &mut PluginStore, _, cx: &mut Context<PluginStore>| {
            let store = cx.entity();
            let weak_store = store.downgrade();
            model.update(cx, |this, cx| {
                this.plugin_stores.push(weak_store);
                cx.subscribe(&store, |this, _, _: &PluginStoreEvent, cx| {
                    this.sync_tool_writes_mirror(cx);
                })
                .detach();
                let weak_model = cx.weak_entity();
                cx.defer(move |cx| {
                    let _ = weak_model.update(cx, |this, cx| this.sync_tool_writes_mirror(cx));
                });
            });
        },
    )
    .detach();
}

pub(crate) fn global(cx: &App) -> Option<Entity<FlowsModel>> {
    cx.try_global::<GlobalFlows>().map(|g| g.0.clone())
}

/// Called by [`crate::app::power`] when AC/battery or macOS thermal state changes.
pub(crate) fn on_power_or_thermal_changed(cx: &mut App) {
    if let Some(model) = global(cx)
        && let Some(service) = &model.read(cx).service
    {
        service.wake();
    }
}

/// Entry point for `HostCall::Automation` from both `PluginStore` and `PluginServices`.
pub(crate) fn handle_plugin_call(
    plugin: &str,
    call: AutomationCall,
    reply: Option<Sender<AutomationReply>>,
    cx: &mut App,
) {
    let Some(model) = global(cx) else {
        if let Some(reply) = reply {
            let _ = reply.send(AutomationReply::Failed("Automations are not ready".into()));
        }
        return;
    };
    model.update(cx, |this, cx| {
        this.handle_plugin_call(plugin, call, reply, cx)
    });
}

pub(crate) fn pending_approvals_count(cx: &App) -> usize {
    global(cx).map_or(0, |m| {
        let snap = &m.read(cx).snapshot;
        snap.pending_approvals.len() + snap.private_approvals.len()
    })
}

pub(crate) fn active_runs_count(cx: &App) -> usize {
    global(cx).map_or(0, |m| m.read(cx).snapshot.active_runs)
}

pub(crate) fn is_kill_switch_active(cx: &App) -> bool {
    global(cx).is_some_and(|m| m.read(cx).snapshot.kill_switch)
}

pub(crate) fn has_paused_queue(cx: &App) -> bool {
    global(cx).is_some_and(|m| !m.read(cx).snapshot.paused_queue.is_empty())
}

// --- Helpers & conversions ---

fn flows_storage_dir() -> PathBuf {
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
