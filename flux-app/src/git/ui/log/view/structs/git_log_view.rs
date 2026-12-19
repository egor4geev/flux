use std::collections::{BTreeSet, HashMap};
use std::sync::Arc;
use std::time::Instant;

use flux_git::{FileRevision, LogCommit, LogFilter, Refs};
use gpui::{Entity, FocusHandle, SharedString, Subscription, Task, UniformListScrollHandle};

use crate::base::input::TextInput;
use crate::base::motion::Disclosure;
use crate::git::GitStore;
use crate::git::commit_details::CommitDetailsView;
use crate::git::graph::GraphLayout;
use crate::git::model::log::view::{Label, LogScope};
use crate::git::ui::log::view::{Editing, Menu, Stale};

pub struct GitLogView {
    pub(in crate::git::ui::log::view) git: Entity<GitStore>,
    pub(in crate::git::ui::log::view) repo: usize,
    pub(in crate::git::ui::log::view) scope: LogScope,
    pub(in crate::git::ui::log::view) filter: LogFilter,
    pub(in crate::git::ui::log::view) commits: Vec<LogCommit>,
    /// A history's revisions (the file's path at each commit), parallel to `commits`.
    pub(in crate::git::ui::log::view) revisions: Vec<FileRevision>,
    pub(in crate::git::ui::log::view) graph: GraphLayout,
    /// Pages of an older reading are dropped.
    pub(in crate::git::ui::log::view) generation: u64,
    pub(in crate::git::ui::log::view) loading: bool,
    /// The rows shown are from before a reading that keeps them on screen ([`GitLogView::refresh`],
    /// [`GitLogView::refilter`]): its first page replaces them all.
    pub(in crate::git::ui::log::view) stale: Option<Stale>,
    /// Shows "Reading…" when a reading that keeps the rows takes long.
    pub(in crate::git::ui::log::view) quiet_task: Option<Task<()>>,
    /// The commits a reading brought that the rows didn't have, and when each starts unfolding
    /// (`crate::base::motion`): kept by the model, as the list recycles its rows; forgotten once done.
    pub(in crate::git::ui::log::view) arrivals: HashMap<String, Instant>,
    /// The last page was short: there is nothing more to read.
    pub(in crate::git::ui::log::view) exhausted: bool,
    pub(in crate::git::ui::log::view) error: Option<SharedString>,
    pub(in crate::git::ui::log::view) load_task: Option<Task<()>>,
    /// Selected rows; `cursor` is the one the keys move, `anchor` where a ⇧-range starts.
    pub(in crate::git::ui::log::view) selected: BTreeSet<usize>,
    pub(in crate::git::ui::log::view) cursor: Option<usize>,
    pub(in crate::git::ui::log::view) anchor: Option<usize>,
    /// After a reading: the commits to select again (by hash), and whether to scroll to them.
    pub(in crate::git::ui::log::view) reselect: Vec<String>,
    /// A commit to show once its page is read (Show Commit in Log).
    pub(in crate::git::ui::log::view) pending: Option<String>,
    pub(in crate::git::ui::log::view) scroll: UniformListScrollHandle,
    pub(in crate::git::ui::log::view) details: Entity<CommitDetailsView>,
    pub(in crate::git::ui::log::view) details_shown: Option<(usize, Vec<String>)>,
    pub(in crate::git::ui::log::view) focus_handle: FocusHandle,
    /// The branches pane is shown: the user's choice, or by default only in a wide window (in a
    /// narrow one it gives its room to the commits' messages).
    pub(in crate::git::ui::log::view) branches_open: Option<bool>,
    /// The window was wide in the last frame.
    pub(in crate::git::ui::log::view) wide: bool,
    pub(in crate::git::ui::log::view) collapsed: BTreeSet<&'static str>,
    /// The sections the user opens and closes: their chevrons turn, their rows unfold.
    pub(in crate::git::ui::log::view) disclosure: Disclosure<&'static str>,
    pub(in crate::git::ui::log::view) search: Entity<TextInput>,
    pub(in crate::git::ui::log::view) search_task: Option<Task<()>>,
    pub(in crate::git::ui::log::view) editing: Option<Editing>,
    pub(in crate::git::ui::log::view) menu: Option<Menu>,
    /// Labels of commits, by hash, from the refs last seen.
    pub(in crate::git::ui::log::view) labels: HashMap<String, Vec<Label>>,
    pub(in crate::git::ui::log::view) refs_seen: Option<Arc<Refs>>,
    pub(in crate::git::ui::log::view) head: Option<String>,
    /// The user's name (`git config user.name`): "me" in the User filter.
    pub(in crate::git::ui::log::view) me: Option<String>,
    pub(in crate::git::ui::log::view) refresh_task: Option<Task<()>>,
    pub(in crate::git::ui::log::view) _subscriptions: Vec<Subscription>,
}
