use std::cell::RefCell;
use std::sync::Arc;
use std::time::Duration;

use flux_plugin::api::dialogs::Form;
use flux_plugin::api::events::Event;
use futures::channel::oneshot;
use gpui::{Context, WeakEntity, Window};

use crate::plugins::PendingQuestion;
use crate::plugins::ui::form::{FormDialog, bind_keys};
use crate::workspace::Workspace;

/// How long an answered form stays for its plugin to ask again (a wrong value) before it closes:
/// under what reads as at once, over what a plugin checking its values takes.
pub(in crate::plugins::ui::form) const RE_ASK_GRACE: Duration = Duration::from_millis(60);

thread_local! {
    /// The form answered last, staying for [`RE_ASK_GRACE`]: its plugin's next form takes it.
    pub(in crate::plugins::ui::form) static ANSWERED: RefCell<Option<(Arc<str>, WeakEntity<FormDialog>)>> =
        const { RefCell::new(None) };
}

/// Shows a plugin's form; the answer goes back to the plugin as `form-answered`. Over Settings
/// (the plugin's page asked for it) it opens on top of them; with another dialog or a popup of
/// the user's open, it waits for it. Asked again right after an answer, the answered dialog takes
/// it in place.
pub(crate) fn ask_form(
    workspace: &mut Workspace,
    plugin: &str,
    id: u64,
    form: &Form,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let plugin: Arc<str> = Arc::from(plugin);
    let answered = ANSWERED
        .with_borrow(|answered| {
            answered
                .as_ref()
                .filter(|(asker, _)| *asker == plugin)
                .and_then(|(_, dialog)| dialog.upgrade())
        })
        .filter(|dialog| dialog.read(cx).answered.is_some());
    if let Some(dialog) = answered {
        let (sender, receiver) = oneshot::channel::<Vec<(String, String)>>();
        dialog.update(cx, |dialog, cx| {
            dialog.ask_again(form.clone(), sender, window, cx)
        });
        send_answer(workspace, plugin, id, receiver, cx);
        return;
    }
    if !workspace.can_ask_plugin_question() {
        let pending = PendingQuestion::Form {
            plugin,
            id,
            form: form.clone(),
        };
        workspace
            .plugins
            .update(cx, |store, _| store.queue_question(pending));
    } else {
        show_form(workspace, plugin, id, form.clone(), window, cx);
    }
}

/// Shows a form now (the overlay window is free, or Settings are open with nothing over them).
pub(crate) fn show_form(
    workspace: &mut Workspace,
    plugin: Arc<str>,
    id: u64,
    form: Form,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    bind_keys(cx);
    let (sender, receiver) = oneshot::channel::<Vec<(String, String)>>();
    let asker = plugin.clone();
    workspace.open_plugin_dialog(window, cx, move |window, cx| {
        FormDialog::new(asker, form, sender, window, cx)
    });
    send_answer(workspace, plugin, id, receiver, cx);
}

/// Sends the plugin the answer the dialog gives through `receiver`.
fn send_answer(
    workspace: &Workspace,
    plugin: Arc<str>,
    id: u64,
    receiver: oneshot::Receiver<Vec<(String, String)>>,
    cx: &mut Context<Workspace>,
) {
    let plugins = workspace.plugins.downgrade();
    cx.spawn(async move |_, cx| {
        // Cancelled, the dialog drops the sender: the answer is none.
        let answer = receiver.await.ok();
        plugins
            .update(cx, |store, _| {
                store.send_to(&plugin, Event::FormAnswered((id, answer)))
            })
            .ok();
    })
    .detach();
}
