use std::collections::{BTreeSet, HashMap, HashSet};

use gpui::{SharedString, Task};

use crate::welcome::ui::languages::Catalog;

pub struct LanguagesStep {
    pub(in crate::welcome::ui::languages) catalog: Option<Catalog>,
    /// The plugins whose languages this Mac has programs for; `None` while looking.
    pub(in crate::welcome::ui::languages) found: Option<HashSet<String>>,
    /// The checked plugins.
    pub(in crate::welcome::ui::languages) chosen: BTreeSet<String>,
    /// The user checked or unchecked a tile: what is found later doesn't change the choice.
    pub(in crate::welcome::ui::languages) touched: bool,
    /// The plugins Flux has (bundled, installed, under development); `None` until read.
    pub(in crate::welcome::ui::languages) installed: Option<HashSet<String>>,
    /// Installs from here that failed, by plugin: why.
    pub(in crate::welcome::ui::languages) failed: HashMap<String, SharedString>,
    /// Plugins installed from here: "ready", not "already installed".
    pub(in crate::welcome::ui::languages) done: HashSet<String>,
    /// The chosen plugins neither installed nor being installed: the main button's count.
    pub(in crate::welcome::ui::languages) pending: usize,
    pub(in crate::welcome::ui::languages) _tasks: Vec<Task<()>>,
}
