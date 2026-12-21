use serde::Deserialize;

use crate::model::manifest::{RawActivation, RawInstall};

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawLanguageServer {
    pub(in crate::model::manifest) id: String,
    pub(in crate::model::manifest) command: String,
    #[serde(default)]
    pub(in crate::model::manifest) args: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) languages: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) extensions: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) file_names: Vec<String>,
    pub(in crate::model::manifest) initialization_options: Option<toml::Value>,
    pub(in crate::model::manifest) settings: Option<toml::Value>,
    pub(in crate::model::manifest) install: Option<RawInstall>,
    /// API 0.4.
    pub(in crate::model::manifest) secondary: Option<bool>,
    /// API 0.4.
    pub(in crate::model::manifest) activation: Option<RawActivation>,
}
