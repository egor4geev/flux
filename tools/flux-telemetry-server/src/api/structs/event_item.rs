use serde::{Deserialize, Serialize};

use super::super::enums::event_kind::EventKind;

/// Single anonymous telemetry event inside a batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventItem {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<crate::api::EventValue>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reason: Option<crate::api::ErrorReason>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub provider: Option<crate::api::AgentProvider>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub adapter: Option<crate::api::DebugAdapterKind>,
    /// Event timestamp as Unix seconds in UTC.
    pub at: i64,
    pub kind: EventKind,
}
