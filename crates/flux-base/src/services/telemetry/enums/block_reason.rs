/// Why telemetry delivery is blocked by the Anti-Junk layers.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BlockReason {
    NoReleaseUrl,
    DebugBuild,
    ScenarioMode,
    CiEnv,
    DoNotTrack,
    NoTelemetryEnv,
    CustomProfile,
    TempOrPlaygroundPath,
}
