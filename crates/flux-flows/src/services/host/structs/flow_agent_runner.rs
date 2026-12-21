use std::path::PathBuf;

use futures::channel::mpsc::UnboundedSender;

use crate::services::host::{FlowHostMirrors, HostUiCommand};

pub(in crate::services::host) struct FlowAgentRunner {
    pub(in crate::services::host) storage_dir: PathBuf,
    pub(in crate::services::host) mirrors: FlowHostMirrors,
    pub(in crate::services::host) ui_tx: UnboundedSender<HostUiCommand>,
}
