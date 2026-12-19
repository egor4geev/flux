use serde::{Deserialize, Serialize};

use crate::services::catalog::IndexEntry;

/// The catalog's index.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Index {
    /// [`INDEX_FORMAT`].
    ///
    /// [`INDEX_FORMAT`]: crate::catalog::INDEX_FORMAT
    pub format: u32,
    /// When it was built (ISO 8601).
    #[serde(default)]
    pub generated: Option<String>,
    pub plugins: Vec<IndexEntry>,
}
