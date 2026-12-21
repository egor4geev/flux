use gpui::{Entity, FocusHandle, ScrollHandle, Subscription};

use crate::GitStore;
use crate::model::rebase::Row;
use flux_editor::Editor;

pub struct RebaseDialog {
    pub(in crate::ui::rebase) git: Entity<GitStore>,
    pub(in crate::ui::rebase) repo: usize,
    pub(in crate::ui::rebase) branch: String,
    pub(in crate::ui::rebase) onto: Option<String>,
    pub(in crate::ui::rebase) rows: Vec<Row>,
    /// Selected rows; `cursor` is where ↑↓ go from, `anchor` where ⇧ extends from.
    pub(in crate::ui::rebase) selected: Vec<usize>,
    pub(in crate::ui::rebase) cursor: usize,
    pub(in crate::ui::rebase) anchor: usize,
    /// The message field: a reword's message or a squash run's.
    pub(in crate::ui::rebase) message: Entity<Editor>,
    /// The row whose message is in the field (by commit).
    pub(in crate::ui::rebase) editing: Option<String>,
    /// Where a dragged row would land (an index between rows).
    pub(in crate::ui::rebase) drop_at: Option<usize>,
    /// The dialog's own focus (the overlay layer watches it): it passes to the list.
    pub(in crate::ui::rebase) focus_handle: FocusHandle,
    pub(in crate::ui::rebase) list_focus: FocusHandle,
    pub(in crate::ui::rebase) scroll: ScrollHandle,
    pub(in crate::ui::rebase) _subscriptions: Vec<Subscription>,
}
