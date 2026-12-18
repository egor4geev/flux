use serde::Deserialize;

use crate::api::QueryPrecedence;
use crate::model::manifest::OneOrMany;

#[derive(Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub(in crate::model::manifest) struct RawLanguage {
    pub(in crate::model::manifest) id: String,
    pub(in crate::model::manifest) name: String,
    #[serde(default)]
    pub(in crate::model::manifest) extensions: Vec<String>,
    #[serde(default)]
    pub(in crate::model::manifest) file_names: Vec<String>,
    /// API 0.4.
    pub(in crate::model::manifest) file_patterns: Option<Vec<String>>,
    #[serde(default)]
    pub(in crate::model::manifest) aliases: Vec<String>,
    pub(in crate::model::manifest) grammar: String,
    pub(in crate::model::manifest) highlights: OneOrMany,
    /// API 0.4.
    pub(in crate::model::manifest) injections: Option<OneOrMany>,
    #[serde(default)]
    pub(in crate::model::manifest) precedence: QueryPrecedence,
    pub(in crate::model::manifest) lsp_id: Option<String>,
    pub(in crate::model::manifest) icon: Option<String>,
    pub(in crate::model::manifest) icon_color: Option<String>,
}
