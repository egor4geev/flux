use serde::Deserialize;

use crate::model::settings::Entry;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::model::settings) struct Document {
    #[serde(default)]
    pub(in crate::model::settings) adapters: Vec<Entry>,
}
