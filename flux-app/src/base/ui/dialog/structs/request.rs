use std::cell::Cell;
use std::rc::Rc;

use crate::base::ui::dialog::Dialog;

/// A dialog on its way from [`ask`](crate::base::ui::dialog::implementations::asking::ask) to the prompt builder.
pub(in crate::base::ui::dialog) struct Request {
    pub(in crate::base::ui::dialog) dialog: Dialog,
    pub(in crate::base::ui::dialog) dont_ask_again: Rc<Cell<bool>>,
}
