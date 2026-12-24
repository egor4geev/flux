//! The Marketplace page, plugin icons, installation dialogs and notifications.

/// The structs, one per file.
mod structs {
    pub(super) mod plugin_catalog;
}
/// Methods, trait implementations and free functions.
mod implementations {
    pub(super) mod icons;
    pub(super) mod installation;
    pub(super) mod labels;
    mod overview;
    mod plugin_catalog;
    mod shelf;
}

use implementations::icons::entry_face;
pub use implementations::icons::entry_icon;
pub use implementations::installation::{install, install_quietly};
pub(crate) use implementations::labels::progress_line;
use implementations::labels::{broken_manifest, note};
pub use structs::plugin_catalog::PluginCatalog;
