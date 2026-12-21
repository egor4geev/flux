use crate::runtime::EventSender;

// --- Active trigger subscriptions (`triggers-changed` & `subscriptions()`) ---

pub(in crate::model::automation) struct TriggerListenerEntry {
    pub(in crate::model::automation) id: u64,
    pub(in crate::model::automation) plugin: String,
    pub(in crate::model::automation) events: EventSender,
}
