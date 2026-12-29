use crate::api::{Arch, OperatingSystem};

use super::validated_event::ValidatedEvent;

/// Canonical, fully validated telemetry batch ready for transactional storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatedBatch {
    pub channel: crate::api::Channel,
    pub system_profile: Option<crate::api::SystemProfile>,
    pub environment: Option<crate::api::EnvironmentProfile>,
    pub batch_id: String,
    pub install_id: String,
    pub app_version: String,
    pub os: OperatingSystem,
    pub arch: Arch,
    pub events: Vec<ValidatedEvent>,
}
