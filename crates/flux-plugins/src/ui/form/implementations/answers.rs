use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use flux_plugin::api::dialogs::Form;
use futures::channel::oneshot;
use gpui::{App, WeakEntity, Window};

use crate::ui::form::FormDialog;

/// How long an answered form stays for its plugin to ask again (a wrong value) before it closes:
/// under what reads as at once, over what a plugin checking its values takes.
pub(in crate::ui::form) const RE_ASK_GRACE: Duration = Duration::from_millis(60);

thread_local! {
    /// The form answered last, staying for [`RE_ASK_GRACE`]: its plugin's next form takes it.
    pub(in crate::ui::form) static ANSWERED: RefCell<Option<(Arc<str>, WeakEntity<FormDialog>)>> =
        const { RefCell::new(None) };
}

/// Reuse the last form only if its owner asked again during the grace period.
pub fn reask(
    plugin: &Arc<str>,
    form: &Form,
    window: &mut Window,
    cx: &mut App,
) -> Option<oneshot::Receiver<Vec<(String, String)>>> {
    let answered = ANSWERED
        .with_borrow(|answered| {
            answered
                .as_ref()
                .filter(|(asker, _)| asker == plugin)
                .and_then(|(_, dialog)| dialog.upgrade())
        })
        .filter(|dialog| dialog.read(cx).answered.is_some());
    if let Some(dialog) = answered {
        let (sender, receiver) = oneshot::channel::<Vec<(String, String)>>();
        dialog.update(cx, |dialog, cx| {
            dialog.ask_again(form.clone(), sender, window, cx)
        });
        Some(receiver)
    } else {
        None
    }
}
