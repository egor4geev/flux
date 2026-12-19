use std::collections::BTreeMap;

use serde::Deserialize;

use crate::model::manifest::HelperFile;

/// One of the plugin's own programs (API 0.5, `[[helpers]]`): Flux downloads the file of the
/// computer's platform, checks its SHA-256 and keeps it apart from the plugin's folder (an update
/// replaces that folder); `process.helper(<name>)` gives its path, which `process.spawn` runs
/// without the `processes` permission.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct HelperSpec {
    /// Lowercase letters, digits and dashes: "fluxgram-helper". On Windows the file is
    /// `<name>.exe`.
    pub name: String,
    /// The file of each platform Flux runs on, by [`HELPER_PLATFORMS`]: "macos-aarch64",
    /// "macos-x86_64", "windows-x86_64", "windows-aarch64".
    ///
    /// [`HELPER_PLATFORMS`]: crate::manifest::HELPER_PLATFORMS
    pub platforms: BTreeMap<String, HelperFile>,
}
