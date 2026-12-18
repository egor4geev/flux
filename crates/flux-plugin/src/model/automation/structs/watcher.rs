use crate::runtime::EventSender;

pub(in crate::model::automation) struct Watcher {
    pub(in crate::model::automation) id: u64,
    pub(in crate::model::automation) plugin: String,
    pub(in crate::model::automation) events: EventSender,
}
