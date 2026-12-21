use crate::api::FlowNotification;

/// Delivers workflow notifications to Flux's notification center and `flux.remote`.
pub trait Notifier: Send + Sync {
    fn notify(&self, notification: FlowNotification);
}
