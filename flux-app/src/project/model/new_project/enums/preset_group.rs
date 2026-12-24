use serde::Deserialize;

/// A heading of the list of presets.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub(crate) enum PresetGroup {
    Basic,
    Web,
    Services,
    Rust,
    Extensions,
}
