use serde::{Deserialize, Serialize};

/// Where a run configuration came from.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConfigSource {
    #[default]
    Auto,
    Project,
}
