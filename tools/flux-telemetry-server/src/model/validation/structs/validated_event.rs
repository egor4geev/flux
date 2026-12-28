use crate::api::EventKind;

/// Canonical validated event with precomputed UTC day string (`YYYY-MM-DD`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedEvent {
    pub at: i64,
    pub day: String,
    pub kind: EventKind,
}
