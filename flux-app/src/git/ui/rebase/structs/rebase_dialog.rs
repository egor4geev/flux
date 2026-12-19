use gpui::{Entity, FocusHandle, ScrollHandle, Subscription, WeakEntity};

use crate::editor::Editor;
use crate::git::model::rebase::Row;
use crate::workspace::Workspace;

pub struct RebaseDialog {
    pub(in crate::git::ui::rebase) workspace: WeakEntity<Workspace>,
    pub(in crate::git::ui::rebase) repo: usize,
    pub(in crate::git::ui::rebase) branch: String,
    pub(in crate::git::ui::rebase) onto: Option<String>,
    pub(in crate::git::ui::rebase) rows: Vec<Row>,
    /// Selected rows; `cursor` is where ↑↓ go from, `anchor` where ⇧ extends from.
    pub(in crate::git::ui::rebase) selected: Vec<usize>,
    pub(in crate::git::ui::rebase) cursor: usize,
    pub(in crate::git::ui::rebase) anchor: usize,
    /// The message field: a reword's message or a squash run's.
    pub(in crate::git::ui::rebase) message: Entity<Editor>,
    /// The row whose message is in the field (by commit).
    pub(in crate::git::ui::rebase) editing: Option<String>,
    /// Where a dragged row would land (an index between rows).
    pub(in crate::git::ui::rebase) drop_at: Option<usize>,
    /// The dialog's own focus (the overlay layer watches it): it passes to the list.
    pub(in crate::git::ui::rebase) focus_handle: FocusHandle,
    pub(in crate::git::ui::rebase) list_focus: FocusHandle,
    pub(in crate::git::ui::rebase) scroll: ScrollHandle,
    pub(in crate::git::ui::rebase) _subscriptions: Vec<Subscription>,
}
