use serde::{Deserialize, Serialize};

/// Cooldown & consecutive-reply streak state per `(flow_id, context_key)`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TargetGuardState {
    pub last_run_unix: Option<u64>,
    pub consecutive_streak: u32,
}
