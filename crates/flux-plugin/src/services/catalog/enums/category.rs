use serde::{Deserialize, Serialize};

/// What kind of plugin it is, for the Marketplace's filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Category {
    Languages,
    Themes,
    Icons,
    Tools,
}
