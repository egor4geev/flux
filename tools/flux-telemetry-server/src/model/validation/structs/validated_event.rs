use crate::api::EventItem;

/// Canonical validated event with precomputed UTC day string (`YYYY-MM-DD`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedEvent {
    pub item: EventItem,
    pub day: String,
}
