//! `agent.open-chats` and `agent.add-to-draft` (plugin API 0.12): the chats open in the window, by
//! their titles only, and a text for the field of one of them. Nothing is sent: the person reads the
//! text in the field, edits it and sends it. The plugins' actions at a session of the console, for the
//! plugins that know no more of the sessions than that.

use flux_plugin::api::agent::OpenChat;
use flux_plugin::api::events::Event;
use gpui::{Context, Entity, EntityId, WeakEntity, Window};

use crate::agents::api::SessionRef;
use crate::agents::chat::AgentChat;
use crate::workspace::Workspace;

/// A chat's id for the plugins: good while its tab is open, and nothing else can be learned by it.
fn chat_id(chat: &Entity<AgentChat>) -> String {
    format!("chat-{}", EntityId::as_u64(chat.entity_id()))
}

/// The chats of the window's tabs, in their order.
pub(crate) fn open(
    workspace: &Workspace,
    window: &Window,
    cx: &mut Context<Workspace>,
) -> Vec<OpenChat> {
    let last = workspace.current_claude_chat(window, cx).or_else(|| {
        workspace
            .claude_last_chat
            .as_ref()
            .and_then(WeakEntity::upgrade)
    });
    workspace
        .claude_chats(cx)
        .iter()
        .map(|chat| {
            let session = chat.read(cx).session().read(cx);
            OpenChat {
                id: chat_id(chat),
                title: session.title().to_string(),
                agent: session.agent_id().as_str().to_string(),
                active: last.as_ref() == Some(chat),
            }
        })
        .collect()
}

/// Puts `text` at the end of the chat's field and brings the chat forward with the caret after it.
pub(crate) fn add_to_draft(
    workspace: &mut Workspace,
    chat: &str,
    text: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<(), String> {
    let found = workspace
        .claude_chats(cx)
        .into_iter()
        .find(|open| chat_id(open) == chat);
    let Some(found) = found else {
        return Err("The chat is closed".into());
    };
    let session = found.read(cx).session().clone();
    // The window the plugin asked from (its notes) gives way to the chat.
    if workspace.plugin_window_open() {
        workspace.dismiss_modal(window, cx);
    }
    workspace.open_claude_session(&session, window, cx);
    found.update(cx, |chat, cx| chat.add_to_draft(text, window, cx));
    Ok(())
}

/// A plugin's `[[agent-actions]]` chosen at a session. A plugin with `agent-remote` has heard it by
/// watching the sessions; one with `agent` alone gets the session's chat, opened: the event names it
/// as `open-chats` does, and nothing else of the session is given.
pub(crate) fn run_action(
    workspace: &mut Workspace,
    session: &SessionRef,
    plugin: &str,
    action: &str,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let watches = workspace
        .plugins
        .read(cx)
        .plugins()
        .iter()
        .find(|one| one.id() == plugin)
        .is_none_or(|one| one.entry.manifest.permissions.claude_remote);
    if watches {
        return;
    }
    let Some(session) = workspace.live_session_of(session, window, cx) else {
        return;
    };
    let chat = workspace.open_claude_session(&session, window, cx);
    let event = Event::AgentAction((chat_id(&chat), action.to_string()));
    workspace.plugins.read(cx).send_to(plugin, event);
}
