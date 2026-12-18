use futures::channel::mpsc::UnboundedSender;

use crate::flows::services::host::{FlowHostMirrors, HostUiCommand};

pub(in crate::flows::services::host) struct FlowLimitsProvider {
    pub(in crate::flows::services::host) mirrors: FlowHostMirrors,
    pub(in crate::flows::services::host) ui_tx: UnboundedSender<HostUiCommand>,
}
