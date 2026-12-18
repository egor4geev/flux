use std::cell::RefCell;
use std::rc::Rc;

use flux_git::GitError;
use futures::channel::oneshot;

use crate::git::ui::branches::dialogs::Done;
use crate::i18n::trf;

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

/// Why checking out `name` can't go without asking: local changes or untracked files in the way
/// (a sentence for the user); none for another failure.
pub(in crate::git::ui::branches::dialogs) fn in_the_way(
    error: &GitError,
    name: &str,
) -> Option<String> {
    let blocked = flux_git::blocked_by(error)?;
    if !blocked.local.is_empty() {
        Some(trf(
            "Local changes are in the way of checking out '{0}'",
            &[&name],
        ))
    } else if !blocked.untracked.is_empty() {
        Some(trf(
            "Untracked files are in the way of checking out '{0}'",
            &[&name],
        ))
    } else {
        None
    }
}
