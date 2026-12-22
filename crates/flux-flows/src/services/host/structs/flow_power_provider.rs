use std::path::PathBuf;

use futures::channel::mpsc::UnboundedSender;

use crate::services::host::HostUiCommand;

pub(in crate::services::host) struct FlowPowerProvider {
    pub(in crate::services::host) storage_dir: PathBuf,
    pub(in crate::services::host) ui_tx: UnboundedSender<HostUiCommand>,
}
