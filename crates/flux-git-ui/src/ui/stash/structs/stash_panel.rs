use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use flux_git::Stash;
use gpui::{Entity, FocusHandle, Subscription, UniformListScrollHandle};

use crate::GitStore;
use crate::model::stash::{StashFiles, StashKey, StashRow};
use crate::ui::changed_files::ChangedFiles;
use crate::ui::stash::Menu;
use flux_base::motion::Disclosure;

/// The Stash tab of the commit window.
pub struct StashPanel {
    pub(in crate::ui::stash) git: Entity<GitStore>,
    pub(in crate::ui::stash) focus_handle: FocusHandle,
    pub(in crate::ui::stash) scroll: UniformListScrollHandle,
    /// The tab is shown: stashes are read only then.
    pub(in crate::ui::stash) active: bool,
    /// Repositories (index, folder name) and their stashes as last read; `loading` — some aren't
    /// read yet.
    pub(in crate::ui::stash) lists: Vec<(usize, String, Arc<Vec<Stash>>)>,
    pub(in crate::ui::stash) loading: bool,
    /// The stashes were read whole once: from now on, new rows arrive.
    pub(in crate::ui::stash) read_once: bool,
    pub(in crate::ui::stash) rows: Vec<StashRow>,
    /// Rows that arrived with a new read, and when they start to unfold: kept until they have.
    pub(in crate::ui::stash) arrivals: HashMap<StashKey, Instant>,
    pub(in crate::ui::stash) selected: Option<StashKey>,
    /// Closed repository nodes.
    pub(in crate::ui::stash) collapsed: HashSet<usize>,
    /// The nodes the user opens and closes: their chevrons turn, the rows they show unfold.
    pub(in crate::ui::stash) disclosure: Disclosure<StashKey>,
    /// The stash whose files are in `files` (or are being read for it), and how that went.
    pub(in crate::ui::stash) shown: Option<(usize, String)>,
    pub(in crate::ui::stash) files_read: StashFiles,
    pub(in crate::ui::stash) files: Entity<ChangedFiles>,
    pub(in crate::ui::stash) menu: Option<Menu>,
    pub(in crate::ui::stash) _subscriptions: Vec<Subscription>,
}
