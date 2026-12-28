use crate::telemetry::Metric;
pub trait TelemetrySink {
    fn record(&self, kind: Metric);
}
