use futures::channel::mpsc::UnboundedSender;

use crate::flows::services::host::HostUiCommand;

pub(in crate::flows::services::host) struct FlowNotifier {
    pub(in crate::flows::services::host) ui_tx: UnboundedSender<HostUiCommand>,
}
