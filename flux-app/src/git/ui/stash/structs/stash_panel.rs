use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Instant;

use flux_git::Stash;
use gpui::{Entity, FocusHandle, Subscription, UniformListScrollHandle};

use crate::base::motion::Disclosure;
use crate::git::GitStore;
use crate::git::model::stash::{StashFiles, StashKey, StashRow};
use crate::git::ui::stash::Menu;

/// The Stash tab of the commit window.
pub struct StashPanel {
    pub(in crate::git::ui::stash) git: Entity<GitStore>,
    pub(in crate::git::ui::stash) focus_handle: FocusHandle,
    pub(in crate::git::ui::stash) scroll: UniformListScrollHandle,
    /// The tab is shown: stashes are read only then.
    pub(in crate::git::ui::stash) active: bool,
    /// Repositories (index, folder name) and their stashes as last read; `loading` — some aren't
    /// read yet.
    pub(in crate::git::ui::stash) lists: Vec<(usize, String, Arc<Vec<Stash>>)>,
    pub(in crate::git::ui::stash) loading: bool,
    /// The stashes were read whole once: from now on, new rows arrive.
    pub(in crate::git::ui::stash) read_once: bool,
    pub(in crate::git::ui::stash) rows: Vec<StashRow>,
    /// Rows that arrived with a new read, and when they start to unfold: kept until they have.
    pub(in crate::git::ui::stash) arrivals: HashMap<StashKey, Instant>,
    pub(in crate::git::ui::stash) selected: Option<StashKey>,
    /// Open stashes, by repository and commit; collapsed repository nodes.
    pub(in crate::git::ui::stash) expanded: HashSet<(usize, String)>,
    pub(in crate::git::ui::stash) collapsed: HashSet<usize>,
    /// The nodes the user opens and closes: their chevrons turn, the rows they show unfold.
    pub(in crate::git::ui::stash) disclosure: Disclosure<StashKey>,
    pub(in crate::git::ui::stash) files: HashMap<(usize, String), StashFiles>,
    pub(in crate::git::ui::stash) menu: Option<Menu>,
    pub(in crate::git::ui::stash) _subscriptions: Vec<Subscription>,
}
