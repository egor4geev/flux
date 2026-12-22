use std::collections::HashMap;
use std::sync::Arc;

use flux_plugin::catalog::Index;
use gpui::SharedString;

use crate::model::catalog::InstallProgress;

/// The catalog's index and the installs from it, for the whole process.
#[derive(Default)]
pub struct Catalog {
    pub(in crate::model::catalog) index: Option<Arc<Index>>,
    /// The disk cache was looked at.
    pub(in crate::model::catalog) disk_checked: bool,
    /// Read from the catalog during this run (the disk cache is only a start).
    pub(in crate::model::catalog) fresh: bool,
    pub(in crate::model::catalog) loading: bool,
    /// Why the last read failed.
    pub(crate) error: Option<SharedString>,
    /// Installs and updates in progress, by plugin id.
    pub(crate) installs: HashMap<SharedString, InstallProgress>,
}
