//! Where plugins come from, as in JetBrains IDEs: bundled into Flux (can be turned off, not
//! removed), installed (a copy in the plugins folder) and under development (the author's folder,
//! linked). A plugin under development overrides an installed or bundled one with the same id, an
//! installed one a bundled one: that's how a bundled plugin is developed and updated.

/// The enums, one per file.
mod enums {
    pub(super) mod plugin_files;
}
/// The structs, one per file.
mod structs {
    pub(super) mod plugin_entry;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod plugin_entry;
    pub(super) mod plugin_files;
    pub(super) mod plugin_scan;
}

pub use enums::plugin_files::PluginFiles;
pub use implementations::plugin_scan::MANIFEST;
pub use implementations::plugin_scan::load_bundled;
pub use implementations::plugin_scan::load_dir;
pub use implementations::plugin_scan::scan;
pub use structs::plugin_entry::PluginEntry;

pub use crate::api::{Bundled, PluginSource, Scan, ScanError};
