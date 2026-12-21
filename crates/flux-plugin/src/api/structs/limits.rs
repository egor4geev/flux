//! One agent's subscription usage.

use crate::api::UsageGroup;

/// One agent's subscription usage.
#[derive(Debug, Clone, PartialEq)]
pub struct Limits {
    /// Agent id: "claude", "gemini", … (API 0.7).
    pub agent: String,
    /// Short display name: "Claude", "Gemini" (API 0.7).
    pub agent_name: String,
    /// The 5-hour window: percent used (0–100), and when it resets (seconds since 1970-01-01 UTC).
    pub five_hour: Option<(u8, i64)>,
    /// The 7-day window, the same way.
    pub seven_day: Option<(u8, i64)>,
    /// A limit is reached: requests fail until it resets.
    pub rejected: bool,
    /// Separate quota pools when the agent reports them (API 0.7).
    pub groups: Vec<UsageGroup>,
}
