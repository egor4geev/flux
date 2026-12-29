use serde::{Deserialize, Serialize};

use super::super::enums::event_kind::EventKind;

/// Single anonymous telemetry event inside a batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventItem {
    /// Event timestamp as Unix seconds in UTC.
    pub at: i64,
    pub kind: EventKind,
}
