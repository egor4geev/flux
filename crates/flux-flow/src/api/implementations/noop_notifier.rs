use crate::api::{FlowNotification, NoopNotifier, Notifier};

impl Notifier for NoopNotifier {
    fn notify(&self, _notification: FlowNotification) {}
}
