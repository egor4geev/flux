use super::super::{
    Arch, CpuCoresBucket, DisplayScale, InstallSource, MonitorsBucket, OperatingSystem, RamBucket,
    ThemeMode, TzBucket, UiLocale, UiScaleBucket,
};

/// Coarse, non-identifying system profile sent with telemetry v2 batches.
#[derive(Clone, Debug, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemProfile {
    pub os: OperatingSystem,
    pub os_major: String,
    pub arch: Arch,
    pub ram_bucket: RamBucket,
    pub cpu_cores_bucket: CpuCoresBucket,
    pub display_scale: DisplayScale,
    pub monitors_bucket: MonitorsBucket,
    pub ui_locale: UiLocale,
    pub ui_scale_bucket: UiScaleBucket,
    pub theme_mode: ThemeMode,
    pub tz_bucket: TzBucket,
    pub install_source: InstallSource,
}
