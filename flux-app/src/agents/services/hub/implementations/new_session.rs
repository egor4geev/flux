use std::cell::RefCell;
use std::path::Path;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use flux_agent::UserInput;
use flux_plugin::claude_remote::{NewSession, RemoteReply};
use futures::channel::oneshot;
use gpui::{App, Entity};

use crate::agents::ClaudeStore;
use crate::agents::services::hub::{agent_display_name, mode_role, read_image};
use crate::agents::session::{Attachment, SessionDraft, SessionEvent};

/// Starts a plugin's new session in the store's window, its chat out of sight, and replies its id.
pub(in crate::agents::services::hub) fn start_new(
    store: &Entity<ClaudeStore>,
    new: NewSession,
    reply: Sender<RemoteReply>,
    cx: &mut App,
) {
    let images = match new
        .images
        .iter()
        .map(|path| read_image(Path::new(path)))
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(images) => images,
        Err(error) => {
            let _ = reply.send(RemoteReply::Failed(error));
            return;
        }
    };
    let agent_req = new
        .agent
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty());
    let agent_name = agent_req
        .map(|id| agent_display_name(id, cx))
        .or_else(|| crate::base::agent_registry::default_agent_name(cx))
        .unwrap_or_else(|| "Agent".into());
    let mode = mode_role(new.mode);
    if let Some(id) = agent_req
        && !crate::base::agent_registry::agent_settings(id, cx).enabled
    {
        let _ = reply.send(RemoteReply::Failed(format!(
            "{agent_name} is turned off in Settings → Agents"
        )));
        return;
    }
    let Some(session) = store.update(cx, |store, cx| {
        store.remote_session(agent_req, None, mode, cx)
    }) else {
        let _ = reply.send(RemoteReply::Failed(format!("{agent_name} isn't ready")));
        return;
    };
    let attachments: Vec<Attachment> = new
        .attachments
        .into_iter()
        .map(|(label, markdown)| Attachment { label, markdown })
        .collect();
    session.update(cx, |session, cx| {
        if let Some(title) = new.title.filter(|title| !title.trim().is_empty()) {
            session.set_title_hint(title.clone());
            session.rename(title, cx);
        }
        match new.prompt.filter(|prompt| !prompt.trim().is_empty()) {
            Some(prompt) => {
                let text = crate::agents::session::with_attachments(&attachments, &prompt);
                session.send(
                    UserInput {
                        text,
                        images,
                        priority: None,
                    },
                    cx,
                );
            }
            // Nothing to send: the chips wait in the chat's field; start ACP if no id yet so
            // remote work gets a persistent session id right away.
            None => {
                session.set_draft(SessionDraft {
                    prompt: None,
                    attachments,
                });
                if session.cli_id().is_none() {
                    session.ensure_started(cx);
                }
            }
        }
    });
    if let Some(id) = session.read(cx).cli_id() {
        let _ = reply.send(RemoteReply::Session(id.to_string()));
        return;
    }
    // ACP agents (Gemini) assign their conversation id on `session/new`: wait for it so the
    // remote plugin binds to the real persistent id.
    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    let tx = Rc::new(RefCell::new(Some(tx)));
    let subscription = cx.subscribe(&session, move |session, event: &SessionEvent, cx| {
        let outcome = if let Some(id) = session.read(cx).cli_id() {
            Some(Ok(id.to_string()))
        } else if matches!(event, SessionEvent::Exited) {
            Some(Err(format!(
                "{agent_name} stopped before starting the session"
            )))
        } else {
            None
        };
        if let Some(outcome) = outcome
            && let Some(tx) = tx.borrow_mut().take()
        {
            let _ = tx.send(outcome);
        }
    });
    cx.spawn(async move |cx| {
        let timer = cx.background_executor().timer(Duration::from_secs(20));
        let answer = match futures::future::select(rx, timer).await {
            futures::future::Either::Left((Ok(Ok(id)), _)) => RemoteReply::Session(id),
            futures::future::Either::Left((Ok(Err(err)), _)) => RemoteReply::Failed(err),
            _ => session
                .read_with(cx, |s, _| s.cli_id().map(str::to_string))
                .ok()
                .flatten()
                .map(RemoteReply::Session)
                .unwrap_or_else(|| {
                    RemoteReply::Failed("Timed out waiting for agent session id".into())
                }),
        };
        drop(subscription);
        let _ = reply.send(answer);
    })
    .detach();
}
