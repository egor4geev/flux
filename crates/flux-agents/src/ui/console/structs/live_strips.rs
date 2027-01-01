use std::cell::Cell;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

use gpui::EntityId;

use crate::model::console::PressGuard;
use crate::ui::console::ShownStrip;

/// What the agents run now, as the console draws it under their sessions.
#[derive(Default)]
pub(in crate::ui::console) struct LiveStrips {
    /// The strips of each live session as last drawn.
    pub(in crate::ui::console) shown: HashMap<EntityId, Vec<ShownStrip>>,
    /// The sessions with all their strips in sight ("N more").
    pub(in crate::ui::console) all: HashSet<EntityId>,
    /// What can be pressed in each session's row, and since when.
    pub(in crate::ui::console) guard: PressGuard<EntityId>,
    /// How wide the console is.
    pub(in crate::ui::console) width: Rc<Cell<f32>>,
}
