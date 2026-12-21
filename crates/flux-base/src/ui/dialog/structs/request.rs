use std::cell::Cell;
use std::rc::Rc;

use crate::ui::dialog::Dialog;

/// A dialog on its way from [`ask`](crate::ui::dialog::implementations::asking::ask) to the prompt builder.
pub(in crate::ui::dialog) struct Request {
    pub(in crate::ui::dialog) dialog: Dialog,
    pub(in crate::ui::dialog) dont_ask_again: Rc<Cell<bool>>,
}
