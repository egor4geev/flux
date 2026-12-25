use std::sync::Arc;

use flux_plugin::api::dialogs::{
    ButtonRole as ApiButtonRole, DialogLevel, FilePick, Question, TextQuestion,
};
use flux_plugin::api::events::Event;
use flux_plugin::log::Level;
use flux_plugin::runtime::HostCall;
use futures::channel::oneshot;
use gpui::prelude::*;
use gpui::{Context, Div, PromptLevel, SharedString, Window};

use super::plugin_editor::editor_call;
use crate::base::dialog::{ButtonRole, Dialog};
use crate::base::icons::IconName;
use crate::base::input_dialog::InputDialog;
use crate::i18n::{tr, trf};
use crate::plugins::actions::{DisablePlugin, RestartPlugin, RunCommand, ShowStopDetails};
use crate::plugins::{InstallFromDisk, OpenManager, PendingQuestion, ReloadDevPlugins};
use crate::workspace::Workspace;

// --- The window's side ---

/// The plugins' actions on the window: their commands, the manager, the notifications about a
/// stopped plugin.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(cx.listener(|this, action: &RunCommand, _, cx| {
        this.plugins.update(cx, |store, cx| {
            store.run_command(&action.plugin, &action.command, action.origin.as_ref(), cx)
        })
    }))
    .on_action(cx.listener(|this, _: &OpenManager, window, cx| {
        crate::frame::settings_view::open(
            this,
            crate::frame::settings_view::Section::Plugins,
            window,
            cx,
        )
    }))
    .on_action(cx.listener(|this, _: &InstallFromDisk, window, cx| {
        crate::plugins::manager::install_from_disk(this.plugins.downgrade(), window, cx)
    }))
    .on_action(cx.listener(|this, _: &ReloadDevPlugins, _, cx| {
        this.plugins
            .update(cx, |store, cx| store.reload_dev_plugins(cx))
    }))
    .on_action(cx.listener(|this, action: &RestartPlugin, _, cx| {
        this.plugins
            .update(cx, |store, cx| store.restart(&action.0, cx))
    }))
    .on_action(cx.listener(|this, action: &DisablePlugin, _, cx| {
        this.plugins
            .update(cx, |store, cx| store.set_enabled(&action.0, false, cx))
    }))
    .on_action(cx.listener(|this, action: &ShowStopDetails, window, cx| {
        show_stop_details(this, &action.0, window, cx)
    }))
}

/// Why a plugin stopped, in a dialog with the whole story; Restart starts it again.
fn show_stop_details(
    workspace: &mut Workspace,
    id: &SharedString,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let store = workspace.plugins.read(cx);
    let Some(name) = store.plugin(id).map(|state| state.name().to_string()) else {
        return;
    };
    // The window's instance, or the plugin's service (API 0.5).
    let reason = store
        .stop_reason(id)
        .or_else(|| crate::plugins::plugin_services::stop_reason(id, cx));
    let Some((error, details)) = reason else {
        // It runs again: nothing to tell.
        return;
    };
    let mut dialog = Dialog::warning(trf("Plugin “{0}” stopped", &[&name]))
        .message(error)
        .primary(tr("Restart"))
        .cancel(tr("Close"));
    if !details.trim().is_empty() {
        dialog = dialog.details(details);
    }
    let answer = dialog.show(window, cx);
    let plugins = workspace.plugins.downgrade();
    let id = id.clone();
    cx.spawn(async move |_, cx| {
        if answer.await == Some(0) {
            plugins.update(cx, |store, cx| store.restart(&id, cx)).ok();
        }
    })
    .detach();
}

/// Carries out a plugin's call that needs the window: a question, a document.
pub(crate) fn handle_call(
    workspace: &mut Workspace,
    plugin: &str,
    call: &HostCall,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match call {
        HostCall::Ask { id, question } => ask(workspace, plugin, *id, question, window, cx),
        HostCall::AskText { id, question } => {
            let pending = PendingQuestion::Text {
                plugin: Arc::from(plugin),
                id: *id,
                question: question.clone(),
            };
            if !workspace.can_ask_plugin_question() {
                // A dialog or a popup of the user's is open: the question waits for it (over
                // Settings it comes at once — the plugin's page asked).
                workspace
                    .plugins
                    .update(cx, |store, _| store.queue_question(pending));
            } else {
                ask_queued(workspace, pending, window, cx);
            }
        }
        HostCall::AskForm { id, form } => {
            super::plugin_form::ask_form(workspace, plugin, *id, form, window, cx)
        }
        HostCall::PickFiles { id, options } => pick_files(workspace, plugin, *id, options, cx),
        HostCall::OpenPicker { id, spec } => {
            super::plugin_picker::open(workspace, plugin, *id, spec, window, cx)
        }
        HostCall::UpdatePicker { id, items, loading } => {
            super::plugin_picker::update(workspace, plugin, *id, items, *loading, window, cx)
        }
        HostCall::ClosePicker { id } => {
            super::plugin_picker::close(workspace, plugin, *id, window, cx)
        }
        // API 0.5: a search bar's field takes the keyboard.
        HostCall::FocusElement {
            window: tool,
            element,
        } => {
            let view = workspace
                .plugins
                .read(cx)
                .tool_windows()
                .iter()
                .find(|known| known.plugin == plugin && known.id == *tool)
                .map(|known| known.view.clone());
            match view {
                Some(view) => {
                    if !view.update(cx, |view, cx| view.focus_field(element, window, cx)) {
                        workspace.plugins.read(cx).log_line(
                            plugin,
                            Level::Warn,
                            &format!("ui.focus: \"{element}\" isn't a text field of \"{tool}\""),
                        );
                    }
                }
                None => workspace.plugins.read(cx).log_line(
                    plugin,
                    Level::Debug,
                    &format!("ui.focus: the window \"{tool}\" isn't open"),
                ),
            }
        }
        HostCall::Editor { call, reply } => editor_call(workspace, plugin, call, reply, window, cx),
        HostCall::Window { call, reply } => {
            super::plugin_calls::window_call(workspace, plugin, call, reply, window, cx)
        }
        // The store carries out the rest itself.
        _ => {}
    }
}

/// The system's file dialog for a plugin (API 0.5); the paths go back as `files-picked` — none
/// when the user cancelled.
fn pick_files(
    workspace: &mut Workspace,
    plugin: &str,
    id: u64,
    options: &FilePick,
    cx: &mut Context<Workspace>,
) {
    let picked = cx.prompt_for_paths(gpui::PathPromptOptions {
        files: !options.directories,
        directories: options.directories,
        multiple: options.multiple,
        prompt: options.prompt.clone().map(SharedString::from),
    });
    let store = workspace.plugins.downgrade();
    let plugin = plugin.to_string();
    cx.spawn(async move |_, cx| {
        let paths = match picked.await {
            Ok(Ok(Some(paths))) => Some(
                paths
                    .iter()
                    .map(|path| path.to_string_lossy().into_owned())
                    .collect(),
            ),
            _ => None,
        };
        store
            .update(cx, |store, _| {
                store.send_to(&plugin, Event::FilesPicked((id, paths)))
            })
            .ok();
    })
    .detach();
}

/// A plugin's question in a Flux dialog; the answer goes back as `dialog-answered`.
fn ask(
    workspace: &mut Workspace,
    plugin: &str,
    id: u64,
    question: &Question,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let level = match question.level {
        DialogLevel::Info => PromptLevel::Info,
        DialogLevel::Warning => PromptLevel::Warning,
        DialogLevel::Critical => PromptLevel::Critical,
    };
    let mut dialog = Dialog::new(level, question.title.clone());
    if let Some(message) = &question.message {
        dialog = dialog.message(message.clone());
    }
    if let Some(details) = &question.details {
        dialog = dialog.details(details.clone());
    }
    for button in &question.buttons {
        let role = match button.role {
            ApiButtonRole::Primary => ButtonRole::Primary,
            ApiButtonRole::Normal => ButtonRole::Normal,
            ApiButtonRole::Danger => ButtonRole::Danger,
            ApiButtonRole::Cancel => ButtonRole::Cancel,
        };
        dialog = dialog.button(button.label.clone(), role);
    }
    if question.buttons.is_empty() {
        dialog = dialog.primary(tr("OK"));
    }
    let answer = dialog.show(window, cx);
    let plugins = workspace.plugins.downgrade();
    let plugin = plugin.to_string();
    cx.spawn(async move |_, cx| {
        let answer = answer.await.map(|index| index as u32);
        plugins
            .update(cx, |store, _| {
                store.send_to(&plugin, Event::DialogAnswered((id, answer)))
            })
            .ok();
    })
    .detach();
}

/// A plugin's question with a text field; the answer goes back as `text-answered` (none when the
/// dialog is dismissed).
fn ask_text(
    workspace: &mut Workspace,
    plugin: Arc<str>,
    id: u64,
    question: TextQuestion,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let (sender, receiver) = oneshot::channel::<String>();
    workspace.open_plugin_dialog(window, cx, move |window, cx| {
        let placeholder = question.placeholder.clone().unwrap_or_default();
        let mut dialog = InputDialog::new(IconName::Puzzle, question.title.clone(), "", window, cx)
            .placeholder(placeholder, cx)
            .text(&question.text, cx)
            .confirm_label(question.confirm.clone());
        if let Some(message) = &question.message {
            dialog = dialog.note(message.clone(), &[]);
        }
        // Dismissed, the dialog drops the sender: the answer is none.
        dialog.on_confirm(move |text, _, _, _| {
            sender.send(text).ok();
        })
    });
    let plugins = workspace.plugins.downgrade();
    cx.spawn(async move |_, cx| {
        let answer = receiver.await.ok();
        plugins
            .update(cx, |store, _| {
                store.send_to(&plugin, Event::TextAnswered((id, answer)))
            })
            .ok();
    })
    .detach();
}

/// The overlay window (or the dialog over Settings) closed: a plugin's question that waited for
/// it is asked now.
pub(crate) fn ask_pending(
    workspace: &mut Workspace,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    if !workspace.can_ask_plugin_question() || !workspace.plugins.read(cx).has_pending_question() {
        return;
    }
    let pending = workspace
        .plugins
        .update(cx, |store, _| store.next_question());
    if let Some(pending) = pending {
        ask_queued(workspace, pending, window, cx);
    }
}

/// Asks a question that may have waited: a text question or a form.
fn ask_queued(
    workspace: &mut Workspace,
    pending: PendingQuestion,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    match pending {
        PendingQuestion::Text {
            plugin,
            id,
            question,
        } => ask_text(workspace, plugin, id, question, window, cx),
        PendingQuestion::Form { plugin, id, form } => {
            super::plugin_form::show_form(workspace, plugin, id, form, window, cx)
        }
        PendingQuestion::Dialog(key) => super::plugin_dialog::show(workspace, key, window, cx),
    }
}
