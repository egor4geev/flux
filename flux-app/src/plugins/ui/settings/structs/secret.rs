use std::cell::Cell;
use std::rc::Rc;

use crate::plugins::ui::settings::Row;

pub(in crate::plugins::ui::settings) struct Secret {
    pub(in crate::plugins::ui::settings) row: Row,
    /// A value is saved: none until it is read (in the background, when the page opens).
    pub(in crate::plugins::ui::settings) saved: Option<bool>,
    /// Bumped by every keystroke: the typed value is saved only if no newer one came.
    pub(in crate::plugins::ui::settings) generation: Rc<Cell<u64>>,
}
