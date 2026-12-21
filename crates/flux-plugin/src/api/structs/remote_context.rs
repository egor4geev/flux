//! Context window utilization for a live session (API 0.7).

/// Context window utilization for a live session (API 0.7).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RemoteContext {
    pub used: u64,
    pub max: u64,
    pub percent: u8,
}
