use serde::Deserialize;

/// A string or a list of them.
#[derive(Deserialize)]
#[serde(untagged)]
pub(in crate::model::manifest) enum OneOrMany {
    One(String),
    Many(Vec<String>),
}
