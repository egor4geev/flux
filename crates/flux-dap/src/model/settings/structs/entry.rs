use std::collections::BTreeMap;

use serde::Deserialize;
use serde_json::Value;

/// An adapter as the project writes it. What it leaves out is taken from the adapter with the same
/// id, if Flux knows one.
#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::model::settings) struct Entry {
    pub(in crate::model::settings) id: String,
    pub(in crate::model::settings) name: Option<String>,
    pub(in crate::model::settings) programs: Option<Vec<String>>,
    pub(in crate::model::settings) languages: Option<Vec<String>>,
    pub(in crate::model::settings) extensions: Option<Vec<String>>,
    pub(in crate::model::settings) command: Option<String>,
    pub(in crate::model::settings) args: Option<Vec<String>>,
    pub(in crate::model::settings) env: Option<BTreeMap<String, String>>,
    pub(in crate::model::settings) attach: Option<bool>,
    /// Laid over the known adapter's: a key it names takes the place of that key.
    pub(in crate::model::settings) arguments: Option<Value>,
}
