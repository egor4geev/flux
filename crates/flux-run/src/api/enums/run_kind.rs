use serde::{Deserialize, Serialize};

/// Category of a run configuration.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunKind {
    #[default]
    App,
    Test,
    Script,
}
