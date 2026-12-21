use crate::runtime::EventSender;

/// An instance's queue; the token tells an instance from the one that replaced it.
pub(in crate::model::services) struct Member {
    pub(in crate::model::services) token: u64,
    pub(in crate::model::services) events: EventSender,
}
