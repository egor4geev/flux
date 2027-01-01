use super::super::Event;
#[derive(Clone, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::services::telemetry) struct Batch {
    pub(in crate::services::telemetry) batch_id: uuid::Uuid,
    #[serde(default)]
    pub(in crate::services::telemetry) channel: Option<super::super::Channel>,
    #[serde(default)]
    pub(in crate::services::telemetry) local: bool,
    #[serde(default)]
    pub(in crate::services::telemetry) app_version: Option<String>,
    pub(in crate::services::telemetry) events: Vec<Event>,
}
