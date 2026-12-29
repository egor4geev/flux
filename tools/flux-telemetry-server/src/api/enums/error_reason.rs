use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum ErrorReason {
    #[serde(rename = "panic")]
    Panic,
    #[serde(rename = "uncaught_exit")]
    UncaughtExit,
    #[serde(rename = "webview_crash")]
    WebviewCrash,
    #[serde(rename = "auth_expired")]
    AuthExpired,
    #[serde(rename = "rate_limit")]
    RateLimit,
    #[serde(rename = "region_blocked")]
    RegionBlocked,
    #[serde(rename = "network_timeout")]
    NetworkTimeout,
    #[serde(rename = "protocol_error")]
    ProtocolError,
    #[serde(rename = "spawn_failed")]
    SpawnFailed,
}
