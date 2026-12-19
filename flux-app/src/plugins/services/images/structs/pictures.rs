use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::plugins::services::images::{Key, Slot};

/// The decoded pictures (a global): by path and size, within [`BUDGET`](crate::plugins::services::images::implementations::cache::BUDGET).
#[derive(Default)]
pub struct Pictures {
    pub(in crate::plugins::services::images) slots: HashMap<Key, Slot>,
    /// The bytes of the ready pictures.
    pub(in crate::plugins::services::images) total: usize,
    /// Paths refused once (outside the plugin's folders): logged once each.
    pub(in crate::plugins::services::images) refused: HashSet<PathBuf>,
    /// Files the user handed to a plugin (its conversation's field), by plugin: its pictures too.
    pub(in crate::plugins::services::images) granted: HashMap<String, HashSet<PathBuf>>,
}
