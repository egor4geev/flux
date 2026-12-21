use futures::channel::mpsc::UnboundedSender;

use crate::services::host::HostUiCommand;

pub(in crate::services::host) struct FlowNotifier {
    pub(in crate::services::host) ui_tx: UnboundedSender<HostUiCommand>,
}
