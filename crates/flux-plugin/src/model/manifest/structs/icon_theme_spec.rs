use serde::Deserialize;

/// A set of file icons: a file in the plugin's folder (its format — `docs/icon-themes.md`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct IconThemeSpec {
    pub file: String,
}
