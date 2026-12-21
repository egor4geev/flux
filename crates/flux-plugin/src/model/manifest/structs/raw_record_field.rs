use serde::Deserialize;

use crate::api::ChoiceOption;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawRecordField {
    pub(in crate::model::manifest) key: String,
    pub(in crate::model::manifest) title: String,
    #[serde(rename = "type")]
    pub(in crate::model::manifest) kind: String,
    pub(in crate::model::manifest) default: Option<toml::Value>,
    #[serde(default)]
    pub(in crate::model::manifest) options: Vec<ChoiceOption>,
}
