use super::super::Event;
#[derive(serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::services::telemetry) struct Batch {
    pub(in crate::services::telemetry) batch_id: uuid::Uuid,
    pub(in crate::services::telemetry) events: Vec<Event>,
}
