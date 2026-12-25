use gpui::{Entity, FocusHandle, ScrollHandle, Subscription};

use crate::GitStore;
use crate::model::rebase::Row;
use crate::ui::rebase::ActionMenu;
use flux_editor::Editor;

pub struct RebaseDialog {
    pub(in crate::ui::rebase) git: Entity<GitStore>,
    pub(in crate::ui::rebase) repo: usize,
    pub(in crate::ui::rebase) branch: String,
    pub(in crate::ui::rebase) onto: Option<String>,
    /// The branch it goes onto, when it was asked for by name.
    pub(in crate::ui::rebase) onto_name: Option<String>,
    /// The action menu of a row, open.
    pub(in crate::ui::rebase) menu: Option<ActionMenu>,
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
