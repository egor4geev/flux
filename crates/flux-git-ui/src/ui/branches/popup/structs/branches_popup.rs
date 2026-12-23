use std::collections::HashSet;
use std::rc::Rc;

use gpui::{
    Entity, FocusHandle, Pixels, Point, SharedString, Subscription, Task, UniformListScrollHandle,
};

use crate::GitStore;
use crate::model::branches::popup::{NodeKey, Row, RowId};
use crate::ui::branches::popup::{Submenu, SubmenuPlacement};
use flux_base::input::TextInput;
use flux_base::motion;

pub struct BranchesPopup {
    pub(in crate::ui::branches::popup) git: Entity<GitStore>,
    pub(in crate::ui::branches::popup) query: Entity<TextInput>,
    pub(in crate::ui::branches::popup) rows: Vec<Row>,
    pub(in crate::ui::branches::popup) selected: usize,
    /// Nodes opened or closed against their default.
    pub(in crate::ui::branches::popup) toggled: HashSet<NodeKey>,
    /// The nodes the user opens and closes: chevrons turn, rows unfold (`flux_base::motion`).
    pub(in crate::ui::branches::popup) disclosure: motion::Disclosure<NodeKey>,
    pub(in crate::ui::branches::popup) submenu: Option<Submenu>,
    /// Where the popup and its submenu were drawn: the submenu's side.
    pub(in crate::ui::branches::popup) placement: Rc<SubmenuPlacement>,
    /// Where the window shows the popup: the rows take the room under it.
    pub(in crate::ui::branches::popup) anchor: Point<Pixels>,
    /// What git failed at while the popup is open.
    pub(in crate::ui::branches::popup) failure: Option<SharedString>,
    /// The row under the pointer, and what resting on it will do (open its submenu, close another).
    pub(in crate::ui::branches::popup) hovered: Option<RowId>,
    pub(in crate::ui::branches::popup) hover_task: Option<Task<()>>,
    pub(in crate::ui::branches::popup) scroll: UniformListScrollHandle,
    /// Where focus was before the popup: an action is dispatched there, keys are looked up there.
    pub(in crate::ui::branches::popup) previous_focus: Option<FocusHandle>,
    /// The repository the window works with now.
    pub(in crate::ui::branches::popup) current_repo: Option<usize>,
    pub(in crate::ui::branches::popup) _subscriptions: Vec<Subscription>,
}
