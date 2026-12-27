use serde::{Deserialize, Serialize};

use super::super::enums::arch::Arch;
use super::super::enums::operating_system::OperatingSystem;
use super::event_item::EventItem;

/// Incoming telemetry event batch sent to `POST /v1/events`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct EventBatch {
    pub batch_id: String,
    pub install_id: String,
    pub app_version: String,
    pub os: OperatingSystem,
    pub arch: Arch,
    pub events: Vec<EventItem>,
}
