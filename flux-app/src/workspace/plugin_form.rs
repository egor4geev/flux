use crate::plugins::{
    PendingQuestion,
    form::{FormDialog, bind_keys, reask},
};
use crate::workspace::Workspace;
use flux_plugin::api::{dialogs::Form, events::Event};
use futures::channel::oneshot;
use gpui::{Context, Window};
use std::sync::Arc;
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
    if let Some(receiver) = reask(&plugin, form, window, cx) {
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
