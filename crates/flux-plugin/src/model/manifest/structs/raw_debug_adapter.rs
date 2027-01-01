use std::collections::BTreeMap;

use serde::Deserialize;

use crate::model::manifest::RawInstall;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawDebugAdapter {
    pub(in crate::model::manifest) id: String,
    pub(in crate::model::manifest) name: Option<String>,
    #[serde(default)]
    pub(in crate::model::manifest) programs: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) languages: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) extensions: Vec<String>,
    pub(in crate::model::manifest) command: String,
    #[serde(default)]
    pub(in crate::model::manifest) args: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) env: BTreeMap<String, String>,
    #[serde(default)]
    pub(in crate::model::manifest) attach: bool,
    pub(in crate::model::manifest) arguments: Option<toml::Table>,
    pub(in crate::model::manifest) install: Option<RawInstall>,
}
