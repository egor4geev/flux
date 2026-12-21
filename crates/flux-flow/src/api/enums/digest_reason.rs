use serde::{Deserialize, Serialize};

/// Why an event was placed in the manual digest instead of running automatically.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DigestReason {
    /// Event was already older than the trigger's stale threshold when received (Flux closed / sleep).
    WhileFluxClosed,
    /// Event waited in the pause queue longer than `max_wait_secs` and went stale.
    ExpiredWhilePaused,
    /// Per-flow pause queue reached capacity and evicted the oldest entry rather than dropping it.
    QueueOverflow,
    /// Pending approval expired before the user responded.
    ApprovalExpired,
    /// Flux exited or crashed while this run was in flight.
    InterruptedByCrash,
}
