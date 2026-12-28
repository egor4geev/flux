/// High-level storage bucket for a telemetry event kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EventCategory {
    TimeBucket,
    Feature,
    Error,
}
