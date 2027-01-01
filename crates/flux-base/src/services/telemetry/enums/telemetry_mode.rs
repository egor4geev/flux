/// Effective telemetry runtime status shown in Settings → System.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum TelemetryMode {
    Active,
    Disabled,
    DevBlocked,
    SandboxBlocked,
}
