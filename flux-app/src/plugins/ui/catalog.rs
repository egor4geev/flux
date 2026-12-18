//! The Marketplace (stage 8.3): the catalog's plugins in Settings → Plugins, as the Marketplace tab
//! of JetBrains IDEs — search, categories, details, Install and Update.
//!
//! The catalog's index lives in [`Catalog`] for the whole process: read from the disk cache on first
//! use, then from the catalog ([`fetch`]) — the Marketplace, the updates at start
//! ([`crate::plugins::updates`]) and the suggestions above the editor ([`crate::plugins::suggestions`])
//! all look at it. Installing from the catalog ([`install`]) downloads the package, checks its
//! SHA-256, asks the question about the plugin's permissions (an update only when it asks for
//! more than the installed version) and installs it as a plugin from disk is installed; the
//! progress is drawn where the install was started from.

/// The enums, one per file.
mod enums {
    pub(super) mod offer;
    pub(super) mod step;
    pub(super) mod tab;
}
/// The structs, one per file.
mod structs {
    pub(super) mod catalog_state;
    pub(super) mod install_progress;
    pub(super) mod plugin_catalog;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod catalog_state;
    pub(super) mod icons;
    mod install_progress;
    pub(super) mod installation;
    pub(super) mod labels;
    pub(super) mod listing;
    mod plugin_catalog;
    mod tab;
}

pub use enums::offer::Offer;
use enums::step::Step;
use enums::tab::Tab;
pub use implementations::icons::*;
pub use implementations::installation::{cancel, install, install_quietly};
use implementations::labels::{
    broken_manifest, category_label, matches, note, readme_body, size_label,
};
pub use implementations::listing::*;
pub use structs::catalog_state::Catalog;
pub use structs::install_progress::InstallProgress;
pub use structs::plugin_catalog::PluginCatalog;
