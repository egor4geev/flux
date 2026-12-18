use std::cell::Cell;
use std::rc::Rc;

use gpui::Entity;

use crate::base::ui::dialog::{Dialog, Ticket};

pub(in crate::base::ui::dialog) struct Queued {
    pub(in crate::base::ui::dialog) dialog: Dialog,
    pub(in crate::base::ui::dialog) ticket: Entity<Ticket>,
    pub(in crate::base::ui::dialog) dont_ask_again: Rc<Cell<bool>>,
}
