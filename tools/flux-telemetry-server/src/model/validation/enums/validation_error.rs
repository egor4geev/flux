/// Rejection reason for an invalid incoming telemetry batch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ValidationError {
    InvalidBatchId,
    InvalidInstallId,
    InvalidAppVersion,
    EmptyEvents,
    TooManyEvents { max: usize, actual: usize },
    InvalidEventTimestamp { index: usize },
}
