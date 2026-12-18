use serde::{Deserialize, Serialize};

/// The files of a release for one platform.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Platform {
    /// The update archive (`.zip` of `Flux.app`, made by `ditto -c -k --keepParent`).
    pub url: String,
    pub size: u64,
    /// Lowercase hex.
    pub sha256: String,
    /// Base64 of the Ed25519 signature of the archive's bytes.
    pub signature: String,
    /// The installer for a first install (`.dmg`, Windows' `-setup.exe`), shown when Flux can't update
    /// itself.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub installer: Option<String>,
}
