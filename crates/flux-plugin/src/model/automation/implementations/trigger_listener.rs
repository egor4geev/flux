use crate::model::automation::{TriggerListener, subscription_registry};

impl Drop for TriggerListener {
    fn drop(&mut self) {
        subscription_registry()
            .lock()
            .unwrap_or_else(|p| p.into_inner())
            .listeners
            .retain(|entry| entry.id != self.id);
    }
}
