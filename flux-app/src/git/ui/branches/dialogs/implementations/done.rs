use std::cell::RefCell;
use std::rc::Rc;

use futures::channel::oneshot;

use crate::git::ui::branches::dialogs::Done;

/// The waiting side of a flow: told once, then gone.
pub(in crate::git::ui::branches::dialogs) type Waiter =
    Rc<RefCell<Option<oneshot::Sender<Result<(), String>>>>>;

/// What a plugin hears when the user said no (Don't Checkout).
pub(crate) const DECLINED: &str = "The user declined";

impl Done {
    /// A plugin waits; `quiet` — the flow asks nothing.
    pub(crate) fn new(sender: oneshot::Sender<Result<(), String>>, quiet: bool) -> Self {
        Done {
            waiter: Some(Rc::new(RefCell::new(Some(sender)))),
            quiet,
        }
    }

    /// Nobody waits: the window's own flows.
    pub(in crate::git::ui::branches::dialogs) fn none() -> Self {
        Done::default()
    }

    pub(crate) fn finish(&self, result: Result<(), String>) {
        let sender = self
            .waiter
            .as_ref()
            .and_then(|cell| cell.borrow_mut().take());
        if let Some(sender) = sender {
            sender.send(result).ok();
        }
    }
}
