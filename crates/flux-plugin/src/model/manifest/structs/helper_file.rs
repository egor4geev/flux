use serde::Deserialize;

/// The file of a helper for one platform.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct HelperFile {
    /// An `https` address; a file ending in `.gz` is unpacked after the check.
    pub url: String,
    /// The SHA-256 of the file at the address (before unpacking), lowercase hex.
    pub sha256: String,
}
