use serde::Deserialize;

use crate::version::Version;

/// The format of a manifest and its version, read even when the rest isn't readable: a newer
/// format is told apart from a broken file.
pub(crate) fn head(bytes: &[u8]) -> Option<(u32, Option<Version>)> {
    #[derive(Deserialize)]
    struct Head {
        format: u32,
        #[serde(default)]
        version: Option<String>,
    }
    let head: Head = serde_json::from_slice(bytes).ok()?;
    let version = head.version.and_then(|text| Version::parse(&text).ok());
    Some((head.format, version))
}
