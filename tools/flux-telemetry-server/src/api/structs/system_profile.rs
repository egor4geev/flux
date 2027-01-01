use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SystemProfile {
    pub os: crate::api::OperatingSystem,
    pub os_major: String,
    pub arch: crate::api::Arch,
    pub ram_bucket: crate::api::RamBucket,
    pub cpu_cores_bucket: crate::api::CpuCoresBucket,
    pub display_scale: crate::api::DisplayScale,
    pub monitors_bucket: crate::api::MonitorsBucket,
    pub ui_locale: crate::api::UiLocale,
    pub ui_scale_bucket: crate::api::UiScaleBucket,
    pub theme_mode: crate::api::ThemeMode,
    pub tz_bucket: crate::api::TzBucket,
    pub install_source: crate::api::InstallSource,
}
