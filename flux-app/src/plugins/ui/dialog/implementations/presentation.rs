use gpui::{App, Context, KeyBinding, Window, actions};

use crate::plugins::ui::dialog::PluginDialog;
use crate::plugins::view::{FocusNextField, FocusPreviousField};
use crate::plugins::{PendingQuestion, ToolKey};
use crate::workspace::Workspace;

actions!(
    plugin_dialog,
    [
        /// Esc, ×: the dialog closes.
        Dismiss,
    ]
);

pub(in crate::plugins::ui::dialog) const CONTEXT: &str = "PluginDialog";

pub fn init(cx: &mut App) {
    let context = Some(CONTEXT);
    crate::base::keymap::bind_keys(
        cx,
        [
            KeyBinding::new("escape", Dismiss, context),
            // With the dialog itself focused (a view without fields): its first field, its last.
            KeyBinding::new("tab", FocusNextField, context),
            KeyBinding::new("shift-tab", FocusPreviousField, context),
        ],
    );
}

/// `ui.show` of a dialog window: it opens over Settings when they are open, as the window's
/// dialog otherwise; another plugin dialog shown gives way. With a dialog or a popup of the
/// user's open, it waits for it to close.
pub(crate) fn show(
    workspace: &mut Workspace,
    key: ToolKey,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(view) = workspace
        .plugins
        .read(cx)
        .tool_window(key)
        .map(|tool| tool.view.clone())
    else {
        return;
    };
    let open = shown(workspace, cx);
    if open == Some(key) {
        return;
    }
    match open {
        // One plugin dialog at a time: the open one closes (its plugin hears it).
        Some(open) => hide(workspace, open, window, cx),
        None if !workspace.can_ask_plugin_question() => {
            workspace.plugins.update(cx, |store, _| {
                store.forget_pending_dialog(key);
                store.queue_question(PendingQuestion::Dialog(key));
            });
            return;
        }
        None => {}
    }
    let plugins = workspace.plugins.downgrade();
    let shown_view = view.clone();
    workspace.open_plugin_dialog(window, cx, move |_, cx| {
        PluginDialog::new(key, plugins, shown_view, cx)
    });
    view.update(cx, |view, cx| view.set_visible(true, cx));
    workspace
        .plugins
        .update(cx, |store, _| store.tool_window_visibility(key, true));
}

/// `ui.hide` of a dialog window (or its plugin went away): it closes, or stops waiting.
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
        .is_some_and(|dialog| dialog.read(cx).key == key)
    {
        workspace.dismiss_over(window, cx);
    } else if workspace
        .modal_view::<PluginDialog>()
        .is_some_and(|dialog| dialog.read(cx).key == key)
    {
        workspace.dismiss_modal(window, cx);
    }
}

/// The window of the plugin dialog open in the window, if one is.
pub(crate) fn shown(workspace: &Workspace, cx: &App) -> Option<ToolKey> {
    workspace
        .over_view::<PluginDialog>()
        .or_else(|| workspace.modal_view::<PluginDialog>())
        .map(|dialog| dialog.read(cx).key)
}
