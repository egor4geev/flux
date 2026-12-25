//! The plugins' windows over the app: dialogs (API 0.5) and large windows (API 0.12).

use crate::plugins::dialog::{DialogFrame, PluginDialog};
use crate::plugins::{PendingQuestion, ToolKey};
use crate::workspace::Workspace;
use gpui::{App, Context, Window};

/// `ui.show` of a dialog or of a large window. A dialog opens over Settings or over the plugins'
/// large window when they are open, as the window's dialog otherwise; a large window takes their
/// place. Another plugin dialog shown gives way. With a dialog or a popup of the user's open, it
/// waits for it to close.
pub(crate) fn show(
    workspace: &mut Workspace,
    key: ToolKey,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some((view, frame)) = workspace
        .plugins
        .read(cx)
        .tool_window(key)
        .map(|tool| (tool.view.clone(), DialogFrame::of(tool)))
    else {
        return;
    };
    let open = shown(workspace, cx);
    if open.contains(&key) {
        return;
    }
    if open.is_empty() && !workspace.can_ask_plugin_question() {
        workspace.plugins.update(cx, |store, _| {
            store.forget_pending_dialog(key);
            store.queue_question(PendingQuestion::Dialog(key));
        });
        return;
    }
    let large = frame.is_large();
    for open in open {
        // One of a kind at a time: the open one closes (its plugin hears it). A dialog stays with
        // the large window under it.
        if large || !is_large(workspace, open, cx) {
            hide(workspace, open, window, cx);
        }
    }
    let plugins = workspace.plugins.downgrade();
    let shown_view = view.clone();
    let build = move |_: &mut Window, cx: &mut Context<PluginDialog>| {
        PluginDialog::new(key, frame, plugins, shown_view, cx)
    };
    if large {
        workspace.toggle_dialog(window, cx, build);
    } else {
        workspace.open_plugin_dialog(window, cx, build);
    }
    view.update(cx, |view, cx| view.set_visible(true, cx));
    workspace
        .plugins
        .update(cx, |store, _| store.tool_window_visibility(key, true));
}

/// The launchpad's icon of a large window, its keys, the palette: opens it, or closes it when it is
/// there. The log, "Changes" and Flux's other large windows give way to it; behind a dialog it
/// stays closed, as they do.
pub(crate) fn toggle(
    workspace: &mut Workspace,
    key: ToolKey,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if is_open(workspace, key, cx) {
        return hide(workspace, key, window, cx);
    }
    workspace.dismiss_big_window(window, cx);
    if workspace.can_ask_plugin_question() {
        show(workspace, key, window, cx);
    }
}

/// `ui.hide` of a window over the app (or its plugin went away): it closes, or stops waiting.
pub(crate) fn hide(
    workspace: &mut Workspace,
    key: ToolKey,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if workspace
        .plugins
        .update(cx, |store, _| store.forget_pending_dialog(key))
    {
        return;
    }
    if workspace
        .over_view::<PluginDialog>()
        .is_some_and(|dialog| dialog.read(cx).key() == key)
    {
        workspace.dismiss_over(window, cx);
    } else if workspace
        .modal_view::<PluginDialog>()
        .is_some_and(|dialog| dialog.read(cx).key() == key)
    {
        workspace.dismiss_modal(window, cx);
    }
}

fn is_large(workspace: &Workspace, key: ToolKey, cx: &App) -> bool {
    workspace
        .plugins
        .read(cx)
        .tool_window(key)
        .is_some_and(|tool| tool.is_large())
}

/// The plugins' windows over the app: a dialog over a large window comes first.
pub(crate) fn shown(workspace: &Workspace, cx: &App) -> Vec<ToolKey> {
    [
        workspace.over_view::<PluginDialog>(),
        workspace.modal_view::<PluginDialog>(),
    ]
    .into_iter()
    .flatten()
    .map(|dialog| dialog.read(cx).key())
    .collect()
}

pub(crate) fn is_open(workspace: &Workspace, key: ToolKey, cx: &App) -> bool {
    shown(workspace, cx).contains(&key)
}
