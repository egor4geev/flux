use serde::{Deserialize, Serialize};

/// A color theme a published plugin adds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndexTheme {
    pub name: String,
    /// "dark" or "light".
    pub appearance: String,
}
