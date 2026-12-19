use serde::Deserialize;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawGrammar {
    pub(in crate::model::manifest) id: String,
    pub(in crate::model::manifest) wasm: Option<String>,
    pub(in crate::model::manifest) symbol: Option<String>,
    pub(in crate::model::manifest) builtin: Option<String>,
}
