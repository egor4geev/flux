use serde::{Deserialize, Serialize};

/// A language a published plugin adds.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndexLanguage {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub extensions: Vec<String>,
    #[serde(default)]
    pub file_names: Vec<String>,
    /// Patterns of file names (API 0.4 `file-patterns`: `.env.*`).
    #[serde(default)]
    pub file_patterns: Vec<String>,
}
