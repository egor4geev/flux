use futures::channel::mpsc::UnboundedSender;

use crate::services::host::{FlowHostMirrors, HostUiCommand};

pub(in crate::services::host) struct FlowPluginToolCaller {
    pub(in crate::services::host) mirrors: FlowHostMirrors,
    pub(in crate::services::host) ui_tx: UnboundedSender<HostUiCommand>,
}
