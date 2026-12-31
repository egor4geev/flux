use crate::{RunDebug, RunKind, RunLanguage};
use std::collections::BTreeMap;

#[derive(serde::Deserialize, serde::Serialize)]
pub(in crate::model::config) struct Entry {
    pub(in crate::model::config) name: String,
    #[serde(default)]
    pub(in crate::model::config) kind: RunKind,
    pub(in crate::model::config) language: Option<RunLanguage>,
    pub(in crate::model::config) command: String,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub(in crate::model::config) args: Vec<String>,
    pub(in crate::model::config) cwd: Option<String>,
    pub(in crate::model::config) pre_launch: Option<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub(in crate::model::config) env: BTreeMap<String, String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(in crate::model::config) debug: Option<RunDebug>,
}
