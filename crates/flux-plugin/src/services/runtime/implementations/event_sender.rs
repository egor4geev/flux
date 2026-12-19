use crate::api::events::Event;
use crate::services::runtime::{Call, EventSender};

impl EventSender {
    pub fn send(&self, event: Event) -> bool {
        self.0.send(Call::Event(Box::new(event))).is_ok()
    }
}
