//! The plugin catalog (stage 8.3), as the Marketplace of JetBrains IDEs: an index of published
//! plugins, read from the catalog repository (`flux-plugins`: the plugins' sources, their packages
//! in GitHub Releases, plugins of other authors come as pull requests, like Zed's extensions).
//!
//! The index (`index.json`) lists every plugin with its manifest, its package (a `.tar.gz` of the
//! plugin's folder, as `install` reads it) and its checksum. Flux keeps the last index it read in
//! its cache, installs a package after checking its SHA-256, finds updates of installed plugins and
//! suggests a plugin for a file Flux has no language for ([`suggest`]).
//!
//! `FLUX_CATALOG_URL` reads another index (`file://` or `https://`): a local index for tests and
//! manual checks before the catalog is published.

/// The enums, one per file.
mod enums {
    pub(super) mod category;
    pub(super) mod claim;
}
/// The structs, one per file.
mod structs {
    pub(super) mod index;
    pub(super) mod index_entry;
    pub(super) mod index_language;
    pub(super) mod index_theme;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod category;
    pub(super) mod index;
    pub(super) mod index_entry;
    pub(super) mod index_language;
    pub(super) mod index_source;
    pub(super) mod language_claims;
    pub(super) mod package_download;
    pub(super) mod plugin_updates;
    pub(super) mod suggestions;
}

pub use enums::category::Category;
pub use implementations::index_source::DEFAULT_INDEX_URL;
pub use implementations::index_source::INDEX_FORMAT;
pub use implementations::index_source::cache_dir;
pub use implementations::index_source::cached;
pub use implementations::index_source::cached_for;
pub use implementations::index_source::fetch;
pub use implementations::index_source::index_url;
pub use implementations::index_source::parse_index;
pub use implementations::package_download::CANCELLED;
pub use implementations::package_download::download;
pub(crate) use implementations::package_download::download_bytes;
pub use implementations::package_download::sha256_hex;
pub use implementations::plugin_updates::compare_versions;
pub use implementations::plugin_updates::is_newer;
pub use implementations::plugin_updates::updates;
pub use implementations::suggestions::suggest;
pub use implementations::suggestions::suggestion_kind;
pub use structs::index::Index;
pub use structs::index_entry::IndexEntry;
pub use structs::index_language::IndexLanguage;
pub use structs::index_theme::IndexTheme;

use enums::claim::Claim;
use implementations::language_claims::best_claim;
use implementations::package_download::read_url;
