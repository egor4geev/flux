/// Strictly categorized crash and CLI error reasons (zero logs, paths, or stderr).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ErrorReason {
    // Crash reasons
    Panic,
    UncaughtExit,
    WebviewCrash,
    // CLI error reasons
    AuthExpired,
    RateLimit,
    RegionBlocked,
    NetworkTimeout,
    ProtocolError,
    SpawnFailed,
}
