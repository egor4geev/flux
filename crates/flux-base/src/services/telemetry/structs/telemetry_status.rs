use super::super::{BlockReason, Channel, TelemetryMode};

/// Snapshot of telemetry state presented in Settings → System.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TelemetryStatus {
    pub mode: TelemetryMode,
    pub channel: Option<Channel>,
    pub install_id: Option<String>,
    pub short_install_id: Option<String>,
    pub last_sent_at: Option<u64>,
    pub last_sent_bytes: Option<usize>,
    pub last_sent_json: Option<String>,
    pub block_reason: Option<BlockReason>,
}
