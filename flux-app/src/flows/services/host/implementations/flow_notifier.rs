use flux_flow::{FlowNotification, Notifier};

use crate::flows::services::host::{FlowNotifier, HostUiCommand};

impl Notifier for FlowNotifier {
    fn notify(&self, notification: FlowNotification) {
        let _ = self
            .ui_tx
            .unbounded_send(HostUiCommand::Notify(notification));
    }
}
