use std::collections::HashMap;
use std::path::Path;
use std::sync::mpsc::Sender;

use flux_plugin::api::contexts::ContextRef;
use flux_plugin::runtime::WindowReply;
use gpui::prelude::*;
use gpui::{App, Context, Div, KeyBinding, Window, actions};

use crate::base::input_dialog::InputDialog;
use crate::base::picker::{self, Picker};
use crate::i18n::{tr, trf};
use crate::project::model::task_contexts::{ContextList, Saved, find, now, put, remove};
use crate::workspace::Workspace;

actions!(contexts, [SaveContext, LoadContext, ClearContext]);

pub fn init(cx: &mut App) {
    crate::base::keymap::bind_keys(
        cx,
        [
            // Clear Context, as in JetBrains.
            KeyBinding::new("alt-shift-x", ClearContext, Some("Workspace")),
            KeyBinding::new(
                "cmd-backspace",
                picker::DeleteSelected,
                Some("Contexts > TextInput"),
            ),
            KeyBinding::new("cmd-backspace", picker::DeleteSelected, Some("Contexts")),
        ],
    );
}

/// The window's commands of contexts.
pub fn workspace_actions(root: Div, cx: &mut Context<Workspace>) -> Div {
    root.on_action(
        cx.listener(|workspace, _: &SaveContext, window, cx| save_context(workspace, window, cx)),
    )
    .on_action(
        cx.listener(|workspace, _: &LoadContext, window, cx| load_context(workspace, window, cx)),
    )
    .on_action(cx.listener(|workspace, _: &ClearContext, window, cx| {
        workspace.close_context_tabs(window, cx)
    }))
}

fn user_key(title: &str) -> String {
    format!("user:{title}")
}

fn plugin_key(plugin: &str, key: &str) -> String {
    format!("plugin:{plugin}:{key}")
}

// --- Plugins ---

/// `contexts.switch` for a plugin: saves the open tabs as `save`, closes them and opens `load`'s →
/// `Done` (the documents come in the background).
pub(crate) fn switch_for_plugin(
    workspace: &mut Workspace,
    plugin: &str,
    save: Option<ContextRef>,
    load: Option<String>,
    reply: Sender<WindowReply>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let Some(root) = workspace.root().map(Path::to_path_buf) else {
        reply
            .send(WindowReply::Done(Err("The window has no project".into())))
            .ok();
        return;
    };
    if let Some(save) = save {
        let tabs = workspace.context_tabs(cx);
        put(
            &root,
            Saved {
                key: plugin_key(plugin, &save.key),
                plugin: Some(plugin.to_string()),
                title: save.title,
                saved_at: now(),
                tabs,
            },
        );
    }
    workspace.close_context_tabs(window, cx);
    if let Some(saved) = load.and_then(|key| find(&root, &plugin_key(plugin, &key))) {
        open(workspace, &saved, window, cx);
    }
    reply.send(WindowReply::Done(Ok(()))).ok();
}

/// `contexts.remove` for a plugin: forgets its saved context `key`.
pub(crate) fn remove_for_plugin(
    workspace: &mut Workspace,
    plugin: &str,
    key: &str,
    _: &mut Context<Workspace>,
) {
    if let Some(root) = workspace.root() {
        remove(root, &plugin_key(plugin, key));
    }
}

// --- The user's commands ---

/// Save Context…: the open tabs under a name (one already saved under it is replaced).
fn save_context(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    if workspace.root().is_none() {
        return workspace.show_message(tr("Contexts are kept by project").into(), cx);
    }
    let this = cx.entity().downgrade();
    workspace.toggle_dialog(window, cx, move |window, cx| {
        InputDialog::new(tr("Save Context"), tr("Context name"), window, cx)
            .subtitle(tr("The open tabs come back with Load Context"))
            .confirm_label(tr("Save"))
            .validate(
                |name, _, _| {
                    if name.trim().is_empty() {
                        Err(tr("Enter a name").into())
                    } else {
                        Ok(())
                    }
                },
                cx,
            )
            .on_confirm(move |name, _, _, cx| {
                this.update(cx, |workspace, cx| save_named(workspace, name.trim(), cx))
                    .ok();
            })
    });
}

fn save_named(workspace: &mut Workspace, name: &str, cx: &mut Context<Workspace>) {
    let Some(root) = workspace.root().map(Path::to_path_buf) else {
        return;
    };
    let tabs = workspace.context_tabs(cx);
    put(
        &root,
        Saved {
            key: user_key(name),
            plugin: None,
            title: name.to_string(),
            saved_at: now(),
            tabs,
        },
    );
    workspace.show_message(trf("Context “{0}” saved", &[&name]).into(), cx);
}

/// Load Context…: the project's contexts in a popup; the chosen one replaces the open tabs.
fn load_context(workspace: &mut Workspace, window: &mut Window, cx: &mut Context<Workspace>) {
    let Some(root) = workspace.root().map(Path::to_path_buf) else {
        return workspace.show_message(tr("Contexts are kept by project").into(), cx);
    };
    let names: HashMap<String, String> = workspace
        .plugins
        .read(cx)
        .plugins()
        .iter()
        .map(|state| (state.id().to_string(), state.name().to_string()))
        .collect();
    let this = cx.entity().downgrade();
    workspace.toggle_modal(window, cx, move |window, cx| {
        Picker::new(ContextList::new(this, root, names), window, cx)
    });
}

/// Replaces the open tabs with a saved context's.
pub(in crate::project::model::task_contexts) fn switch_to(
    workspace: &mut Workspace,
    saved: &Saved,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    workspace.close_context_tabs(window, cx);
    open(workspace, saved, window, cx);
}

/// Opens a context's tabs after the open ones: the documents read in the background, the chats
/// resumed from their transcripts.
fn open(
    workspace: &mut Workspace,
    saved: &Saved,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    // The user asked for the context: its tabs come into sight now. They arrive later, read and
    // resumed in the background, and an arrival doesn't take Automations away by itself.
    workspace.leave_flows(window, cx);
    let tabs = &saved.tabs;
    workspace.open_saved_tabs(
        tabs.files.clone(),
        tabs.active,
        tabs.active_chat.clone(),
        window,
        cx,
    );
    if tabs.chats.is_empty() {
        return;
    }
    let store = workspace.claude.clone();
    let history = store.update(cx, |store, cx| store.history(cx));
    let chats = tabs.chats.clone();
    let active = tabs.active_chat.clone();
    cx.spawn(async move |_, cx| {
        let sessions = history.await;
        store
            .update(cx, |store, cx| {
                for chat in &chats {
                    if let Some(saved) = sessions.iter().find(|saved| saved.id == chat.session) {
                        let active = active.as_deref() == Some(chat.session.as_str());
                        store.reopen(saved, active, cx);
                    }
                }
            })
            .ok();
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_keep_plugins_and_the_user_apart() {
        assert_eq!(user_key("Release"), "user:Release");
        assert_eq!(
            plugin_key("flux.yandex", "TRACK-142"),
            "plugin:flux.yandex:TRACK-142"
        );
        assert_ne!(plugin_key("a.b", "c"), plugin_key("a", "b:c"));
    }
}
