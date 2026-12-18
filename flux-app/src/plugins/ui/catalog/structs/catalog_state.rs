use std::collections::HashMap;
use std::sync::Arc;

use flux_plugin::catalog::Index;
use gpui::SharedString;

use crate::plugins::ui::catalog::InstallProgress;

/// The catalog's index and the installs from it, for the whole process.
#[derive(Default)]
pub struct Catalog {
    pub(in crate::plugins::ui::catalog) index: Option<Arc<Index>>,
    /// The disk cache was looked at.
    pub(in crate::plugins::ui::catalog) disk_checked: bool,
    /// Read from the catalog during this run (the disk cache is only a start).
    pub(in crate::plugins::ui::catalog) fresh: bool,
    pub(in crate::plugins::ui::catalog) loading: bool,
    /// Why the last read failed.
    pub(in crate::plugins::ui::catalog) error: Option<SharedString>,
    /// Installs and updates in progress, by plugin id.
    pub(in crate::plugins::ui::catalog) installs: HashMap<SharedString, InstallProgress>,
}
