use super::entry::Entry;

#[derive(serde::Deserialize)]
pub(in crate::model::config) struct Document {
    #[serde(default)]
    pub(in crate::model::config) run: Vec<Entry>,
}
