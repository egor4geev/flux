//! Window-side MCP dispatch. A caller is always identified by the emitting entity.
use super::{Workspace, subagent_worktrees};
use crate::agents::{
    AgentStore, ShowSession,
    api::TaintSource,
    mailbox::{EnqueueOutcome, Envelope, EnvelopeKind},
    session::{AgentSession, SubagentPolicy},
    tools,
};
use crate::base::{dialog::Dialog, notifications::Notification, settings};
use crate::i18n::{tr, trf};
use flux_agent::ToolOutput;
use gpui::{App, AppContext, Context, Entity, EntityId, Task, Window};
use serde_json::{Value, json};
use std::time::SystemTime;

fn required<'a>(input: &'a Value, key: &str) -> Result<&'a str, String> {
    input[key]
        .as_str()
        .filter(|s| !s.trim().is_empty())
        .ok_or_else(|| format!("Expected a nonempty {key}."))
}

fn number(input: &Value, key: &str, default: usize) -> Result<usize, String> {
    input.get(key).map_or(Ok(default), |v| {
        v.as_u64()
            .and_then(|n| usize::try_from(n).ok())
            .ok_or_else(|| format!("Invalid {key}."))
    })
}

fn page_bounds(input: &Value) -> Result<(usize, usize, usize), String> {
    let limit = number(input, "limit", 20)?;
    if !(1..=100).contains(&limit) {
        return Err("Expected limit from 1 to 100.".into());
    }
    Ok((
        number(input, "offset", 0)?,
        number(input, "char_offset", 0)?,
        limit,
    ))
}

fn status(store: &AgentStore, child: &Entity<AgentSession>, cx: &App) -> Value {
    let s = child.read(cx);
    let id = AgentStore::mailbox_address(child, cx);
    let mut result = tools::agent_status(
        s.model(),
        store.mailbox_queue_len(&id),
        s.subagent_policy().and_then(|p| p.worktree_path.as_deref()),
    );
    if result["status"] == "interrupted"
        && let Some(tool) = s.refused_child_tool()
    {
        result["last_error"] = json!(format!("Read-only tool denied: {tool}"));
    }
    if let Some((state, error)) = s.launch_status() {
        result["status"] = json!(state);
        result["last_error"] = json!(error);
        if state == "waiting_permission" {
            result["pending_kind"] = json!("permission");
            result["pending_detail"] = json!("Start an editing subagent");
        }
    }
    result
}

/// The status quotes the child: what it asks, its plan or its error.
fn has_words_of_child(status: &Value) -> bool {
    ["pending_detail", "last_error"]
        .iter()
        .any(|key| status[key].as_str().is_some_and(|text| !text.is_empty()))
}

/// The parent reads words of the child: with text of other people in the child's conversation, there
/// is some in the parent's too.
fn note_text_of_child(parent: &Entity<AgentSession>, child: &Entity<AgentSession>, cx: &mut App) {
    if child.read(cx).taint().is_none() {
        return;
    }
    let source = TaintSource::Agent(child.read(cx).title().to_string());
    parent.update(cx, |parent, cx| parent.note_foreign_text(source, cx));
}

/// `list_subagents`.
fn list(
    store: &Entity<AgentStore>,
    parent: &Entity<AgentSession>,
    children: &[Entity<AgentSession>],
    cx: &mut App,
) -> Value {
    let all = store.read(cx);
    let items = children.iter().map(|child| {
        let mut item = status(all, child, cx);
        item["session_id"] = json!(AgentStore::mailbox_address(child, cx));
        item["title"] = json!(child.read(cx).title().to_string());
        item["agent"] = json!(child.read(cx).agent_id().as_str());
        item
    });
    let items: Vec<Value> = items.collect();
    for (child, item) in children.iter().zip(&items) {
        if has_words_of_child(item) {
            note_text_of_child(parent, child, cx);
        }
    }
    Value::Array(items)
}

pub(super) fn call(
    workspace: &mut Workspace,
    caller: EntityId,
    tool: &str,
    input: &Value,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Task<ToolOutput>, String> {
    let store = workspace.claude.read(cx);
    let parent = store.session(caller).ok_or("Unknown caller.")?.clone();
    let p = parent.read(cx);
    if p.is_subagent() || p.is_flow() || !settings::agents(cx).flux_tools {
        return Err("Agent management is disabled for this session.".into());
    }
    let id = p.cli_id().ok_or("Parent has no session ID.")?.to_owned();
    let mut children = store
        .sessions()
        .iter()
        .filter(|child| tools::owns_child(&id, child.read(cx).parent_session_id()));
    let output = match tool {
        "spawn_agent" | "list_subagents" if input.get("session_id").is_some() => {
            return Err("Unexpected session_id.".into());
        }
        "spawn_agent" => spawn(workspace, &parent, input, window, cx)?,
        "list_subagents" => {
            let children: Vec<_> = children.cloned().collect();
            list(&workspace.claude, &parent, &children, cx)
        }
        _ => {
            let target = required(input, "session_id")?;
            let child = children
                .find(|child| {
                    child.read(cx).cli_id() == Some(target)
                        || AgentStore::draft_address(child) == target
                })
                .ok_or("Not an open child of this parent.")?
                .clone();
            let key = AgentStore::mailbox_address(&child, cx);
            match tool {
                "get_agent_status" => {
                    let status = status(store, &child, cx);
                    if has_words_of_child(&status) {
                        note_text_of_child(&parent, &child, cx);
                    }
                    status
                }
                "read_agent_messages" => {
                    let (offset, start, limit) = page_bounds(input)?;
                    let (messages, next) =
                        tools::messages(child.read(cx).model(), offset, limit, start)?;
                    let mut result = status(store, &child, cx);
                    if !messages.is_empty() {
                        note_text_of_child(&parent, &child, cx);
                    }
                    workspace.claude.update(cx, |store, cx| {
                        store.answer_read(&id, &key, &child, &messages, cx);
                    });
                    result["messages"] = Value::Array(messages);
                    if let Some(next) = next {
                        result["next"] = next;
                    }
                    result
                }
                "interrupt_agent" => {
                    if pending(&workspace.claude, &child, cx) {
                        cancel(
                            &workspace.claude,
                            &child,
                            tr("Subagent launch cancelled").into(),
                            cx,
                        );
                    } else if child.read(cx).can_be_stopped() {
                        child.update(cx, |s, cx| s.interrupt_from_parent(cx));
                    } else {
                        return Err("No active turn.".into());
                    }
                    json!({"session_id":target,"status":"interrupted"})
                }
                "send_agent_message" => {
                    if child
                        .read(cx)
                        .subagent_policy()
                        .is_some_and(|s| s.mode_role != flux_agent::ModeRole::Plan)
                        && p.model().info.current_mode_role() == flux_agent::ModeRole::Plan
                    {
                        return Err("Plan mode cannot direct an editing subagent.".into());
                    }
                    let message =
                        envelope(p, required(input, "message")?, EnvelopeKind::ParentFollowUp)?;
                    let state = enqueue(&workspace.claude, &key, message, cx)?;
                    json!({"session_id":target,"status":state})
                }
                _ => return Err("Unknown agent tool.".into()),
            }
        }
    };
    Ok(Task::ready(ToolOutput::text(output.to_string())))
}

fn envelope(parent: &AgentSession, body: &str, kind: EnvelopeKind) -> Result<Envelope, String> {
    Ok(Envelope {
        foreign: parent.taint().map(|_| parent.title().to_string()),
        from_session_id: parent.cli_id().ok_or("Missing parent ID.")?.into(),
        from_label: parent
            .model()
            .info
            .title
            .clone()
            .filter(|title| !title.trim().is_empty())
            .unwrap_or_else(|| parent.descriptor().name.clone()),
        answer: None,
        created_at: SystemTime::now(),
        body: body.into(),
        kind,
    })
}

fn enqueue(
    store: &Entity<AgentStore>,
    id: &str,
    message: Envelope,
    cx: &mut App,
) -> Result<&'static str, String> {
    match store.update(cx, |store, cx| store.enqueue_mailbox(id, message, cx)) {
        EnqueueOutcome::TargetUnavailable { reason } => Err(reason),
        EnqueueOutcome::DeliveredNow => Ok("working"),
        EnqueueOutcome::Queued { .. } => Ok("queued"),
        EnqueueOutcome::QueuedPaused { .. } => Ok("paused"),
    }
}

fn spawn(
    workspace: &Workspace,
    parent: &Entity<AgentSession>,
    input: &Value,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) -> Result<Value, String> {
    for key in ["model", "effort"] {
        if input.get(key).is_some() {
            required(input, key)?;
        }
    }
    let title = required(input, "title")?;
    let prompt = required(input, "prompt")?;
    let agent = required(input, "agent")?;
    let worktree = input.get("use_worktree").map_or(Ok(false), |v| {
        v.as_bool().ok_or("Expected boolean use_worktree.")
    })?;
    let p = parent.read(cx);
    let (role, confirm) = tools::delegation(
        p.model().info.current_mode_role(),
        required(input, "mode")?,
        worktree,
    )?;
    let message = envelope(p, prompt, EnvelopeKind::ParentTask)?;
    let policy = SubagentPolicy {
        parent_session_id: message.from_session_id.clone(),
        parent_entity_id: Some(parent.entity_id()),
        worktree_path: None,
        mode_role: role,
    };
    let root = if worktree {
        Some(
            workspace
                .root()
                .ok_or("Open a Git project first.")?
                .to_owned(),
        )
    } else {
        None
    };
    let store = workspace.claude.clone();
    let child = store
        .update(cx, |s, cx| {
            s.new_subagent_session(Some(agent), Some(role), policy, cx)
        })
        .ok_or("Agent unavailable or unsupported permission mode.")?;
    child.update(cx, |s, cx| {
        s.rename(title.into(), cx);
        if let Some(model) = input["model"].as_str() {
            s.set_model(Some(model.into()), cx)
        }
        if let Some(effort) = input["effort"].as_str() {
            s.set_effort(Some(effort.into()), cx)
        }
        if confirm || worktree {
            s.reserve_subagent(confirm)
        }
    });
    let id = AgentStore::mailbox_address(&child, cx);
    let mut state = enqueue(&store, &id, message, cx)?;
    if confirm || worktree {
        state = if confirm {
            "waiting_permission"
        } else {
            "working"
        };
        let approval = confirm.then(|| {
            Dialog::warning(trf(
                "Allow {0} to edit files?",
                &[&child.read(cx).descriptor().name],
            ))
            .message(if worktree {
                tr("Start the subagent in a separate Git worktree.")
            } else {
                tr("Start the subagent in the current project.")
            })
            .details(format!("{title}\n\n{prompt}"))
            .primary(tr("Allow"))
            .cancel(tr("Cancel"))
            .show(window, cx)
        });
        prepare(store, child, root, approval, window, cx);
    }
    Ok(json!({"session_id":id,"status":state}))
}

fn pending(store: &Entity<AgentStore>, child: &Entity<AgentSession>, cx: &App) -> bool {
    store.read(cx).session(child.entity_id()).is_some()
        && child
            .read(cx)
            .launch_status()
            .is_some_and(|(state, _)| matches!(state, "working" | "waiting_permission"))
}

fn cancel(store: &Entity<AgentStore>, child: &Entity<AgentSession>, error: String, cx: &mut App) {
    if !pending(store, child, cx) {
        return;
    }
    let id = AgentStore::mailbox_address(child, cx);
    let Some(parent) = child.read(cx).parent_session_id().map(str::to_owned) else {
        return;
    };
    let reply = Envelope {
        foreign: None,
        from_session_id: id.clone(),
        from_label: child.read(cx).title().to_string(),
        body: error.clone(),
        answer: None,
        created_at: SystemTime::now(),
        kind: EnvelopeKind::SubagentReply,
    };
    child.update(cx, |s, cx| s.close_subagent_launch(error, cx));
    store.update(cx, |s, cx| s.clear_mailbox(&id, cx));
    let _ = enqueue(store, &parent, reply, cx);
}

fn prepare(
    store: Entity<AgentStore>,
    child: Entity<AgentSession>,
    root: Option<std::path::PathBuf>,
    approval: Option<impl Future<Output = Option<usize>> + 'static>,
    window: &mut Window,
    cx: &mut Context<Workspace>,
) {
    let base = settings::file_path(cx);
    cx.spawn_in(window, async move |this, cx| {
        let denied = if let Some(answer) = approval {
            answer.await != Some(0)
        } else {
            false
        };
        let start = this.update(cx, |_, cx| {
            if !pending(&store, &child, cx) {
                return false;
            }
            if denied {
                cancel(&store, &child, tr("Subagent launch cancelled").into(), cx);
                return false;
            }
            child.update(cx, |s, _| s.reserve_subagent(false));
            true
        });
        if !matches!(start, Ok(true)) {
            return;
        }
        let result = if let Some(root) = root {
            cx.background_spawn(async move { subagent_worktrees::create(root, base).map(Some) })
                .await
        } else {
            Ok(None)
        };
        let _ = this.update_in(cx, |workspace, window, cx| match result {
            Ok(handle) if pending(&store, &child, cx) => {
                let path = handle.as_ref().map(|h| h.path.clone());
                if let Some(handle) = handle {
                    subagent_worktrees::watch(&child, handle, window, cx)
                }
                child.update(cx, |s, cx| s.activate_subagent(path, cx));
                let key = AgentStore::mailbox_address(&child, cx);
                store.update(cx, |s, cx| s.resume_mailbox(&key, cx));
            }
            Ok(Some(handle)) => subagent_worktrees::remove(handle, cx),
            Err(error) => {
                let failure = Notification::error(tr("The subagent didn't start"))
                    .body(trf("Could not create worktree. {0}", &[&error]))
                    .action(tr("Open chat"), ShowSession(child.entity_id()));
                workspace.notify(failure, cx);
                cancel(
                    &store,
                    &child,
                    trf("Could not create worktree. {0}", &[&error]),
                    cx,
                )
            }
            _ => {}
        });
    })
    .detach();
}
