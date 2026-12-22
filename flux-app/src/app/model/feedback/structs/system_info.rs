#[cfg(doc)]
use crate::app::model::feedback::{build_version, machine};

/// What a report says about this Flux and this Mac.
#[derive(Debug, Clone, Default)]
pub struct SystemInfo {
    /// [`build_version`].
    pub version: String,
    /// "macOS 26.1 (25B78)".
    pub macos: String,
    /// "Apple M3 Pro, arm64, 36 GB"; under Rosetta "…, x86_64 (Rosetta), …".
    pub hardware: String,
    /// The interface language: "English", "Русский"; empty in [`machine`].
    pub language: String,
    /// The plugins that aren't built in, by id, with their versions: ("flux.rust", "0.1.0"); one
    /// under development or turned off says so after its version ("0.1.0, development").
    pub plugins: Vec<(String, String)>,
}
