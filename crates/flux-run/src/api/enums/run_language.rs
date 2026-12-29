use serde::{Deserialize, Serialize};

/// Ecosystem/language tag used for icons and grouping in the UI.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RunLanguage {
    Rust,
    #[serde(alias = "javascript")]
    JavaScript,
    Python,
    Go,
    Cpp,
    Make,
    Shell,
    #[default]
    Generic,
}
