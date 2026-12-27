/// Result of ingesting a validated telemetry batch.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum IngestOutcome {
    Accepted(usize),
    Duplicate,
}
