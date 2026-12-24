use std::cell::Cell;
use std::collections::{BTreeSet, HashMap};
use std::rc::Rc;
use std::sync::Arc;
use std::time::Instant;

use flux_git::{FileRevision, LogCommit, LogFilter, Refs};
use gpui::{
    Entity, FocusHandle, Pixels, Point, SharedString, Subscription, Task, UniformListScrollHandle,
};

use crate::GitStore;
use crate::commit_details::CommitDetailsView;
use crate::graph::GraphLayout;
use crate::model::log::view::{Label, LogScope, Reach};
use crate::ui::diff_pane::DiffPane;
use crate::ui::log::view::{Editing, Menu, Stale};
use flux_base::input::TextInput;
use flux_base::motion::Disclosure;

pub struct GitLogView {
    pub(in crate::ui::log::view) git: Entity<GitStore>,
    pub(in crate::ui::log::view) repo: usize,
    pub(in crate::ui::log::view) scope: LogScope,
    pub(in crate::ui::log::view) filter: LogFilter,
    pub(in crate::ui::log::view) commits: Vec<LogCommit>,
    /// A history's revisions (the file's path at each commit), parallel to `commits`.
    pub(in crate::ui::log::view) revisions: Vec<FileRevision>,
    pub(in crate::ui::log::view) graph: GraphLayout,
    /// Which commits are in HEAD's history: the others are muted.
    pub(in crate::ui::log::view) reach: Reach,
    /// Pages of an older reading are dropped.
    pub(in crate::ui::log::view) generation: u64,
    pub(in crate::ui::log::view) loading: bool,
    /// The rows shown are from before a reading that keeps them on screen ([`GitLogView::refresh`],
    /// [`GitLogView::refilter`]): its first page replaces them all.
    pub(in crate::ui::log::view) stale: Option<Stale>,
    /// Shows "Reading…" when a reading that keeps the rows takes long.
    pub(in crate::ui::log::view) quiet_task: Option<Task<()>>,
    /// The commits a reading brought that the rows didn't have, and when each starts unfolding
    /// (`flux_base::motion`): kept by the model, as the list recycles its rows; forgotten once done.
    pub(in crate::ui::log::view) arrivals: HashMap<String, Instant>,
    /// The last page was short: there is nothing more to read.
    pub(in crate::ui::log::view) exhausted: bool,
    pub(in crate::ui::log::view) error: Option<SharedString>,
    pub(in crate::ui::log::view) load_task: Option<Task<()>>,
    /// Selected rows; `cursor` is the one the keys move, `anchor` where a ⇧-range starts.
    pub(in crate::ui::log::view) selected: BTreeSet<usize>,
    pub(in crate::ui::log::view) cursor: Option<usize>,
    pub(in crate::ui::log::view) anchor: Option<usize>,
    /// After a reading: the commits to select again (by hash), and whether to scroll to them.
    pub(in crate::ui::log::view) reselect: Vec<String>,
    /// A commit to show once its page is read (Show Commit in Log).
    pub(in crate::ui::log::view) pending: Option<String>,
    pub(in crate::ui::log::view) scroll: UniformListScrollHandle,
    pub(in crate::ui::log::view) details: Entity<CommitDetailsView>,
    /// A history's diff: the file in the commit under the cursor.
    pub(in crate::ui::log::view) diff: Entity<DiffPane>,
    pub(in crate::ui::log::view) focus_handle: FocusHandle,
    /// The width of the view as last drawn: the columns that fit in it.
    pub(in crate::ui::log::view) width: Rc<Cell<f32>>,
    /// The sections of the tree of branches the user closed.
    pub(in crate::ui::log::view) collapsed: BTreeSet<String>,
    /// The sections the user opens and closes: their chevrons turn, their rows unfold.
    pub(in crate::ui::log::view) disclosure: Disclosure<String>,
    pub(in crate::ui::log::view) search: Entity<TextInput>,
    pub(in crate::ui::log::view) search_task: Option<Task<()>>,
    pub(in crate::ui::log::view) editing: Option<Editing>,
    /// Where the filter clicked last is: its menu and the field under it open there.
    pub(in crate::ui::log::view) filter_at: Point<Pixels>,
    pub(in crate::ui::log::view) menu: Option<Menu>,
    /// Labels of commits, by hash, from the refs last seen.
    pub(in crate::ui::log::view) labels: HashMap<String, Vec<Label>>,
    pub(in crate::ui::log::view) refs_seen: Option<Arc<Refs>>,
    pub(in crate::ui::log::view) head: Option<String>,
    /// The user's name (`git config user.name`): "me" in the User filter.
    pub(in crate::ui::log::view) me: Option<String>,
    pub(in crate::ui::log::view) refresh_task: Option<Task<()>>,
    pub(in crate::ui::log::view) _subscriptions: Vec<Subscription>,
}
