use serde::Deserialize;

/// A change to a file a preset takes from elsewhere (Flux's plugin template), made before the
/// project's name goes in. `from` stands in the file exactly once.
#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::project::model::new_project) struct Replacement {
    pub file: String,
    pub from: String,
    pub to: String,
}
