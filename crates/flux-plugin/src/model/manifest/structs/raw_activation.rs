use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawActivation {
    #[serde(default)]
    pub(in crate::model::manifest) files: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) dependencies: Vec<String>,
}
