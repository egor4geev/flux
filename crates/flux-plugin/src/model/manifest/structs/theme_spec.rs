use serde::Deserialize;

/// A color theme: a file in the plugin's folder (its format — `docs/themes.md`).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct ThemeSpec {
    pub file: String,
}
