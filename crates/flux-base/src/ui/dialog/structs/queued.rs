use std::cell::Cell;
use std::rc::Rc;

use gpui::Entity;

use crate::ui::dialog::{Dialog, Ticket};

pub(in crate::ui::dialog) struct Queued {
    pub(in crate::ui::dialog) dialog: Dialog,
    pub(in crate::ui::dialog) ticket: Entity<Ticket>,
    pub(in crate::ui::dialog) dont_ask_again: Rc<Cell<bool>>,
}
