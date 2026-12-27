use super::super::Metric;
#[derive(Clone, Copy, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::services::telemetry) struct Event {
    pub(in crate::services::telemetry) at: u64,
    pub(in crate::services::telemetry) kind: Metric,
}
