use serde_json::Value;

use crate::model::manifest::SettingKind;

/// A setting of the plugin: Settings → the plugin shows a form of them.
#[derive(Debug, Clone, PartialEq)]
pub struct SettingSpec {
    pub key: String,
    pub title: String,
    pub description: Option<String>,
    pub kind: SettingKind,
    /// The value until the user changes it, as JSON.
    pub default: Value,
}
