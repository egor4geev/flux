use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::services::catalog::{Category, IndexLanguage, IndexTheme};

/// A published plugin: its latest version.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IndexEntry {
    pub id: String,
    pub name: String,
    pub version: String,
    /// The plugin API version (`"0.3"`): Flux installs only the ones it runs.
    pub api: String,
    #[serde(default)]
    pub description: String,
    #[serde(default)]
    pub authors: Vec<String>,
    #[serde(default)]
    pub repository: Option<String>,
    #[serde(default)]
    pub categories: Vec<Category>,
    /// The package's `flux-plugin.toml`, as it is: the details and the install question read it.
    pub manifest: String,
    /// The package: a `.tar.gz` of the plugin's folder.
    pub download: String,
    /// The package's SHA-256, in lowercase hex.
    pub sha256: String,
    /// The package's size in bytes.
    pub size: u64,
    /// The plugin's icon (a 16×16 SVG), to show before it is installed.
    #[serde(default)]
    pub icon_svg: Option<String>,
    /// The plugin's README (Markdown).
    #[serde(default)]
    pub readme: Option<String>,
    /// The languages it adds: what [`suggest`] looks at.
    ///
    /// [`suggest`]: crate::catalog::suggest
    #[serde(default)]
    pub languages: Vec<IndexLanguage>,
    /// The color themes it adds.
    #[serde(default)]
    pub themes: Vec<IndexTheme>,
    /// The names of the sets of file icons it adds.
    #[serde(default)]
    pub icon_themes: Vec<String>,
    /// When this version was published (ISO 8601 date).
    #[serde(default)]
    pub updated: Option<String>,
    /// The plugin's translations of its manifest's strings (`locales/<language>.toml`), by
    /// language: the English text is the key, as everywhere in Flux.
    #[serde(default)]
    pub locales: BTreeMap<String, BTreeMap<String, String>>,
}
