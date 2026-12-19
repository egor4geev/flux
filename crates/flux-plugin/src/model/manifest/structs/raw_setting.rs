use serde::Deserialize;

use crate::api::ChoiceOption;
use crate::model::manifest::RawRecordField;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawSetting {
    pub(in crate::model::manifest) key: String,
    pub(in crate::model::manifest) title: String,
    pub(in crate::model::manifest) description: Option<String>,
    #[serde(rename = "type")]
    pub(in crate::model::manifest) kind: String,
    pub(in crate::model::manifest) default: Option<toml::Value>,
    pub(in crate::model::manifest) min: Option<i64>,
    pub(in crate::model::manifest) max: Option<i64>,
    #[serde(default)]
    pub(in crate::model::manifest) options: Vec<ChoiceOption>,
    /// A button's command and its argument.
    pub(in crate::model::manifest) command: Option<String>,
    pub(in crate::model::manifest) argument: Option<String>,
    /// The fields of a `records` setting.
    #[serde(default)]
    pub(in crate::model::manifest) fields: Vec<RawRecordField>,
}
