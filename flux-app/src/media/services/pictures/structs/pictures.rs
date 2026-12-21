use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use crate::media::services::pictures::{Key, Slot};

/// The decoded pictures (a global): by path and size, within [`BUDGET`](crate::media::services::pictures::implementations::cache::BUDGET).
#[derive(Default)]
pub struct Pictures {
    pub(in crate::media::services::pictures) slots: HashMap<Key, Slot>,
    /// The bytes of the ready pictures.
    pub(in crate::media::services::pictures) total: usize,
    /// Paths refused once (outside the plugin's folders): logged once each.
    pub(in crate::media::services::pictures) refused: HashSet<PathBuf>,
    /// Files the user handed to a plugin (its conversation's field), by plugin: its pictures too.
    pub(in crate::media::services::pictures) granted: HashMap<String, HashSet<PathBuf>>,
}
