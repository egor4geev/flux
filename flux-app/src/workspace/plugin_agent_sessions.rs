//! `agent.new-session` (plugin API 0.3–0.7): a plugin opens a coding agent session with its
//! context — "Discuss with {agent}" (attached chip, field takes the keyboard) or "Plan with
//! {agent}" (plan mode, sent at once) — targeting either the user's default enabled agent or a
//! specific agent id (`spec.agent`, API 0.7).
//!
//! When `spec.send` is true and the agent allocates its conversation id during startup (ACP/Gemini)
//! rather than pre-allocating one (Claude), the reply waits asynchronously for the session id (or
//! process exit) so remote callers such as `tasks.run` receive the real persistent id.

use std::cell::RefCell;
use std::rc::Rc;
use std::sync::mpsc::Sender;
use std::time::Duration;

use flux_agent::{ModeRole, UserInput};
use flux_plugin::api::agent::SessionSpec;
use flux_plugin::manifest::ClaudeToolSpec;
use flux_plugin::runtime::WindowReply;
use futures::channel::oneshot;
use gpui::{App, Context, Entity, Window};

use crate::agents::api::TaintSource;
use crate::agents::session::{
    AgentSession, Attachment, SessionDraft, SessionEvent, with_attachments,
};
use crate::agents::{self, CliState};
use crate::workspace::Workspace;

/// Maximum time to wait for an ACP agent to assign its conversation id after `send`.
const SESSION_ID_WAIT: Duration = Duration::from_secs(15);

/// Opens a new agent session for a plugin and replies with its id (synchronously when known, or
/// asynchronously once an ACP agent completes `session/new`).
pub(crate) fn new_session(
    workspace: &mut Workspace,
    plugin: &str,
    spec: &SessionSpec,
    reply: Sender<WindowReply>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let target_id = spec
        .agent
        .as_deref()
        .map(str::trim)
        .filter(|id| !id.is_empty());

    let factory = if let Some(id) = target_id {
        let Some(factory) = crate::base::agent_registry::factory(id, cx) else {
            let _ = reply.send(WindowReply::Session(Err(format!("Unknown agent \"{id}\""))));
            return;
        };
        if !crate::base::agent_registry::agent_settings(id, cx).enabled {
            let name = &factory.descriptor().name;
            let _ = reply.send(WindowReply::Session(Err(format!(
                "{name} is turned off in Settings → Agents"
            ))));
            return;
        }
        factory
    } else {
        let Some(factory) = crate::base::agent_registry::default_enabled_factory(cx) else {
            let _ = reply.send(WindowReply::Session(Err(
                "No coding agent is turned on in Settings → Agents".into(),
            )));
            return;
        };
        factory
    };

    let agent_id = factory.descriptor().id.as_str().to_string();
    let agent_name = factory.descriptor().name.clone();
    let mode = spec.plan_mode.then_some(ModeRole::Plan);

    let agent_ready = workspace.claude.read(cx).is_agent_ready(&agent_id);
    if target_id.is_some() && !agent_ready {
        let cli = workspace
            .claude
            .read(cx)
            .agent_state(&agent_id)
            .map(|s| s.cli.clone())
            .unwrap_or(CliState::Checking);
        window.dispatch_action(Box::new(agents::NewSession), cx);
        let _ = reply.send(WindowReply::Session(Err(not_ready(&agent_name, &cli))));
        return;
    }

    let session = workspace
        .claude
        .update(cx, |store, cx| store.new_session_for(target_id, mode, cx));
    let Some(session) = session else {
        let cli = workspace
            .claude
            .read(cx)
            .agent_state(&agent_id)
            .map(|s| s.cli.clone())
            .unwrap_or_else(|| workspace.claude.read(cx).cli().clone());
        // The console shows what's wrong and how to fix it (install, sign in).
        window.dispatch_action(Box::new(agents::NewSession), cx);
        let _ = reply.send(WindowReply::Session(Err(not_ready(&agent_name, &cli))));
        return;
    };

    let attachments = attachments_of(spec);
    let title = spec
        .title
        .as_deref()
        .map(str::trim)
        .filter(|title| !title.is_empty())
        .map(str::to_string);
    let prompt = spec
        .prompt
        .clone()
        .filter(|prompt| !prompt.trim().is_empty());

    let mut sent = false;
    if prompt.is_some() {
        note_words_of(plugin, workspace, &session, cx);
    }
    session.update(cx, |session, cx| {
        if let Some(title) = title {
            // At once, before the agent confirms it: remote work names the session by it.
            session.set_title_hint(title.clone());
            session.rename(title, cx);
        }
        if spec.send {
            let text = with_attachments(&attachments, prompt.as_deref().unwrap_or_default());
            if !text.trim().is_empty() {
                sent = true;
                session.send(
                    UserInput {
                        text,
                        images: Vec::new(),
                        priority: None,
                    },
                    cx,
                );
            }
        } else {
            // The chat's field takes it when the chat is made (the session was just added).
            session.set_draft(SessionDraft {
                prompt,
                attachments,
            });
        }
    });

    if let Some(id) = session.read(cx).cli_id() {
        let _ = reply.send(WindowReply::Session(Ok(id.to_string())));
        return;
    }
    if !sent {
        // Interactive draft session (e.g. "Discuss with Gemini" or FluxGram "Reply with Gemini"):
        // stays lazy until the user sends the first message, so no empty conversation is created.
        let _ = reply.send(WindowReply::Session(Ok(String::new())));
        return;
    }

    wait_for_session_id(&session, agent_name, reply, cx);
}

fn attachments_of(spec: &SessionSpec) -> Vec<Attachment> {
    let attachments = spec.attachments.iter();
    let attachments = attachments.map(|attachment| Attachment {
        label: attachment.label.clone(),
        markdown: attachment.markdown.clone(),
    });
    attachments.collect()
}

/// Marks the chat that begins with the words of `plugin`, which are the person's to the agent: they
/// may be somebody else's, unless all its tools say that they bring no such text. An attachment
/// marks the chat by itself.
fn note_words_of(
    plugin: &str,
    workspace: &Workspace,
    session: &Entity<AgentSession>,
    cx: &mut App,
) {
    let plugins = workspace.plugins.read(cx).plugins();
    let found = plugins.iter().find(|one| one.id() == plugin);
    let tools = found.map_or(&[][..], |one| &one.entry.manifest.tools);
    if !has_foreign_text(tools) {
        return;
    }
    let name = found.map_or_else(|| plugin.to_owned(), |one| one.name().to_string());
    let source = TaintSource::Plugin(name);
    session.update(cx, |session, cx| session.note_foreign_text(source, cx));
}

/// A plugin without tools says nothing of where its texts are from.
fn has_foreign_text(tools: &[ClaudeToolSpec]) -> bool {
    tools.is_empty() || tools.iter().any(ClaudeToolSpec::is_foreign_text)
}

/// Waits for `session` to report its persistent agent session id (e.g. ACP `session/new` reply)
/// or exit, then sends `WindowReply::Session`.
fn wait_for_session_id(
    session: &Entity<AgentSession>,
    agent_name: String,
    reply: Sender<WindowReply>,
    cx: &mut Context<Workspace>,
) {
    let (tx, rx) = oneshot::channel::<Result<String, String>>();
    let tx = Rc::new(RefCell::new(Some(tx)));
    let subscription = cx.subscribe(session, move |_, session, event: &SessionEvent, cx| {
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
    let session = session.clone();
    cx.spawn(async move |_, cx| {
        let timer = cx.background_executor().timer(SESSION_ID_WAIT);
        let result = match futures::future::select(rx, timer).await {
            futures::future::Either::Left((Ok(res), _)) => res,
            _ => session
                .read_with(cx, |s, _| s.cli_id().map(str::to_string))
                .ok()
                .flatten()
                .map(Ok)
                .unwrap_or_else(|| Err("Timed out waiting for agent session id".into())),
        };
        drop(subscription);
        let _ = reply.send(WindowReply::Session(result));
    })
    .detach();
}

/// Why a session can't start: what the plugin hears.
fn not_ready(agent_name: &str, cli: &CliState) -> String {
    match cli {
        CliState::Missing => format!("{agent_name} isn't installed"),
        CliState::SignedOut { .. } => format!("{agent_name} isn't signed in"),
        CliState::Failed(_) => format!("{agent_name} doesn't answer"),
        CliState::NoGitBash => format!("{agent_name} needs Git for Windows"),
        CliState::Checking | CliState::Ready { .. } => format!("{agent_name} isn't ready yet"),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn says_why_agent_is_not_ready() {
        assert_eq!(
            not_ready("Gemini", &CliState::Missing),
            "Gemini isn't installed"
        );
        assert_eq!(
            not_ready("Claude", &CliState::Failed("broken".into())),
            "Claude doesn't answer"
        );
        assert_eq!(
            not_ready("Gemini", &CliState::Checking),
            "Gemini isn't ready yet"
        );
    }

    #[test]
    fn a_plugins_words_are_somebody_elses_unless_it_says_otherwise() {
        let tool = |write, foreign_text| ClaudeToolSpec {
            name: "get".into(),
            title: String::new(),
            description: String::new(),
            schema: None,
            write,
            target_arg: None,
            foreign_text,
            always_ask: false,
        };
        assert!(has_foreign_text(&[]));
        assert!(has_foreign_text(&[tool(false, None)]));
        assert!(has_foreign_text(&[
            tool(true, None),
            tool(false, Some(true))
        ]));
        assert!(!has_foreign_text(&[
            tool(true, None),
            tool(false, Some(false))
        ]));
    }

    #[test]
    fn attachments_go_before_the_message() {
        let attachments = [Attachment {
            label: "TRACK-142".into(),
            markdown: "# Fix the \"sign-in\"\n\nIt fails.\n".into(),
        }];
        assert_eq!(
            with_attachments(&attachments, "Plan it"),
            "<attachment name=\"TRACK-142\">\n# Fix the \"sign-in\"\n\nIt fails.\n</attachment>\
             \n\nPlan it"
        );
        assert_eq!(
            with_attachments(&attachments, "  "),
            "<attachment name=\"TRACK-142\">\n# Fix the \"sign-in\"\n\nIt fails.\n</attachment>"
        );
        assert_eq!(with_attachments(&[], "Hi"), "Hi");
    }
}
