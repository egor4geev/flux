use std::path::PathBuf;
use std::sync::Arc;

use flux_flow::{HostServices, SystemClock};
use futures::channel::mpsc::UnboundedSender;

use crate::flows::services::host::{
    FlowAgentDirectory, FlowAgentRunner, FlowFluxOps, FlowHostMirrors, FlowLimitsProvider,
    FlowNotifier, FlowPluginToolCaller, FlowPowerProvider, FlowRegionProvider, HostUiCommand,
};

/// Builds the complete [`HostServices`] bundle injected into [`flux_flow::FlowEngine`].
pub(crate) fn build_host_services(
    storage_dir: PathBuf,
    mirrors: FlowHostMirrors,
    ui_tx: UnboundedSender<HostUiCommand>,
) -> HostServices {
    let notifier = Arc::new(FlowNotifier {
        ui_tx: ui_tx.clone(),
    });
    HostServices {
        clock: Arc::new(SystemClock),
        agents: Arc::new(FlowAgentDirectory {
            mirrors: mirrors.clone(),
        }),
        limits: Arc::new(FlowLimitsProvider {
            mirrors: mirrors.clone(),
            ui_tx: ui_tx.clone(),
        }),
        region: Arc::new(FlowRegionProvider {
            mirrors: mirrors.clone(),
        }),
        power: Arc::new(FlowPowerProvider {
            storage_dir: storage_dir.clone(),
            ui_tx: ui_tx.clone(),
        }),
        runner: Arc::new(FlowAgentRunner {
            storage_dir: storage_dir.clone(),
            mirrors: mirrors.clone(),
            ui_tx: ui_tx.clone(),
        }),
        tools: Arc::new(FlowPluginToolCaller {
            mirrors,
            ui_tx: ui_tx.clone(),
        }),
        flux_ops: Arc::new(FlowFluxOps { storage_dir }),
        notifier,
    }
}
