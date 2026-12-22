use serde::Deserialize;

/// An item of the status bar; the plugin sets its text.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct StatusItemSpec {
    pub id: String,
}
