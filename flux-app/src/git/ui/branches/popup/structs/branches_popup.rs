use std::collections::HashSet;
use std::rc::Rc;

use gpui::{Entity, FocusHandle, Subscription, Task, UniformListScrollHandle};

use crate::base::input::TextInput;
use crate::base::motion;
use crate::git::GitStore;
use crate::git::model::branches::popup::{NodeKey, Row, RowId};
use crate::git::ui::branches::popup::{Submenu, SubmenuPlacement};

pub struct BranchesPopup {
    pub(in crate::git::ui::branches::popup) git: Entity<GitStore>,
    pub(in crate::git::ui::branches::popup) query: Entity<TextInput>,
    pub(in crate::git::ui::branches::popup) rows: Vec<Row>,
    pub(in crate::git::ui::branches::popup) selected: usize,
    /// Nodes opened or closed against their default.
    pub(in crate::git::ui::branches::popup) toggled: HashSet<NodeKey>,
    /// The nodes the user opens and closes: chevrons turn, rows unfold (`crate::base::motion`).
    pub(in crate::git::ui::branches::popup) disclosure: motion::Disclosure<NodeKey>,
    pub(in crate::git::ui::branches::popup) submenu: Option<Submenu>,
    /// Where the popup and its submenu were drawn: the submenu's side.
    pub(in crate::git::ui::branches::popup) placement: Rc<SubmenuPlacement>,
    /// The row under the pointer, and what resting on it will do (open its submenu, close another).
    pub(in crate::git::ui::branches::popup) hovered: Option<RowId>,
    pub(in crate::git::ui::branches::popup) hover_task: Option<Task<()>>,
    pub(in crate::git::ui::branches::popup) scroll: UniformListScrollHandle,
    /// Where focus was before the popup: an action is dispatched there, keys are looked up there.
    pub(in crate::git::ui::branches::popup) previous_focus: Option<FocusHandle>,
    /// The repository the window works with now.
    pub(in crate::git::ui::branches::popup) current_repo: Option<usize>,
    pub(in crate::git::ui::branches::popup) _subscriptions: Vec<Subscription>,
}
