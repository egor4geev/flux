use serde::{Deserialize, Serialize};
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum InstallSource {
    #[serde(rename = "dmg")]
    VDmg,
    #[serde(rename = "zip")]
    VZip,
    #[serde(rename = "installer_exe")]
    VInstallerExe,
    #[serde(rename = "updater")]
    VUpdater,
    #[serde(rename = "unknown")]
    VUnknown,
}
