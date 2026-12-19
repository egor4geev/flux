//! A live session's commands to Codex: prompts, renames, the server's own requests and the
//! refresh of the usage limits.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::factory::{AgentError, AgentEvent};
use flux_agent::types::{MessageLifecycle, Priority, UserInput};
use futures::channel::mpsc as async_mpsc;
use serde_json::Value;

use crate::model::factory::{ConnectionState, RPC_TIMEOUT};
use crate::process::{AppServerProcess, lock};
use crate::protocol::{
    parse_rate_limits, rate_limits_read_params, sandbox_policy_json, thread_name_set_params,
    turn_interrupt_params, turn_start_params, turn_steer_params,
};
use crate::translate::RequestAction;

const LIMITS_COOLDOWN: Duration = Duration::from_secs(60);

pub(in crate::model::factory) fn dispatch_send(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    thread_id: String,
    uuid: String,
    input: UserInput,
) -> Result<(), AgentError> {
    let process = process.clone();
    let state = state.clone();
    let events_tx = events_tx.clone();
    thread::Builder::new()
        .name("codex-turn".into())
        .spawn(move || {
            let (active_turn, model, effort, approval_policy, sandbox_policy) = {
                let guard = lock(&state);
                let (sandbox, approval) = guard
                    .policy
                    .effective_sandbox_and_approval(&guard.active_mode);
                (
                    guard.translator.active_turn_id().map(str::to_string),
                    guard.active_model.clone(),
                    guard.active_effort.clone(),
                    approval.to_string(),
                    sandbox_policy_json(sandbox, &guard.policy.additional_dirs),
                )
            };

            if let Some(turn_id) = active_turn {
                if input.priority == Some(Priority::Now) {
                    let _ = process.request_sync(
                        "turn/interrupt",
                        turn_interrupt_params(&thread_id, &turn_id),
                        Duration::from_secs(5),
                    );
                } else {
                    match process.request_sync(
                        "turn/steer",
                        turn_steer_params(&thread_id, &turn_id, &input),
                        RPC_TIMEOUT,
                    ) {
                        Ok(Ok(_)) => {
                            let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                                uuid,
                                state: MessageLifecycle::Started,
                            });
                            return;
                        }
                        // Inactive turn race (`PROTOCOL.md`): fall through to `turn/start`.
                        Ok(Err(rpc)) if rpc.code == -32600 => {}
                        Ok(Err(rpc)) => {
                            report_turn_start_error(&events_tx, uuid, rpc.to_string());
                            return;
                        }
                        Err(err) => {
                            report_turn_start_error(&events_tx, uuid, err.to_string());
                            return;
                        }
                    }
                }
            }

            let params = turn_start_params(
                &thread_id,
                &input,
                model.as_deref(),
                effort.as_deref(),
                Some(&approval_policy),
                Some(&sandbox_policy),
                None,
            );
            match process.request_sync("turn/start", params, RPC_TIMEOUT) {
                Ok(Ok(val)) => {
                    if let Some(tid) = val["turn"]["id"].as_str().filter(|s| !s.is_empty()) {
                        let mut guard = lock(&state);
                        if guard.translator.active_turn_id().is_none() {
                            guard.translator.set_active_turn_id(Some(tid.to_string()));
                        }
                    }
                    let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                        uuid,
                        state: MessageLifecycle::Started,
                    });
                }
                Ok(Err(rpc)) => report_turn_start_error(&events_tx, uuid, rpc.to_string()),
                Err(err) => report_turn_start_error(&events_tx, uuid, err.to_string()),
            }
        })
        .map_err(AgentError::Io)?;
    Ok(())
}

fn report_turn_start_error(
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    uuid: String,
    message: String,
) {
    let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
        uuid,
        state: MessageLifecycle::Cancelled,
    });
    let _ = events_tx.unbounded_send(AgentEvent::TurnFinished(flux_agent::TurnSummary {
        duration: Duration::ZERO,
        cost_usd: 0.0,
        is_error: true,
        reason: Some("error".into()),
        errors: vec![message],
        new_lsp_errors: None,
    }));
    let _ = events_tx.unbounded_send(AgentEvent::Idle);
}

/// The longest name a first prompt gives a chat, in characters.
const PROMPT_TITLE_CHARS: usize = 100;

/// A chat's name from its first prompt: the prompt's first non-empty line, at most
/// [`PROMPT_TITLE_CHARS`] characters.
pub(in crate::model::factory) fn prompt_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= PROMPT_TITLE_CHARS {
        return Some(line.to_string());
    }
    let cut: String = line.chars().take(PROMPT_TITLE_CHARS).collect();
    Some(format!("{}…", cut.trim_end()))
}

pub(in crate::model::factory) fn dispatch_rename(
    process: &Arc<AppServerProcess>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    thread_id: String,
    title: String,
) {
    let process = process.clone();
    let events_tx = events_tx.clone();
    let _ = thread::Builder::new()
        .name("codex-rename".into())
        .spawn(move || {
            if let Ok(Ok(_)) = process.request_sync(
                "thread/name/set",
                thread_name_set_params(&thread_id, &title),
                Duration::from_secs(10),
            ) {
                let _ = events_tx.unbounded_send(AgentEvent::TitleUpdated(title));
            }
        });
}

pub(in crate::model::factory) fn handle_server_request(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    id: Value,
    method: &str,
    params: &Value,
) {
    let known = matches!(
        method,
        "item/fileChange/requestApproval"
            | "item/commandExecution/requestApproval"
            | "item/permissions/requestApproval"
            | "item/tool/requestUserInput"
            | "mcpServer/elicitation/request"
    );
    if !known {
        let _ = process.respond_error(&id, -32601, &format!("Unsupported method: {method}"));
        return;
    }
    // An approved command runs outside the sandbox, where Codex reports no file changes: the
    // project's state is recorded before it can run, so the turn knows what it changed. Taken off
    // the lock — git may take a moment.
    let snapshot = (method == "item/commandExecution/requestApproval"
        && !lock(state).translator.auto_approves_commands())
    .then(|| params["cwd"].as_str().filter(|cwd| !cwd.is_empty()))
    .flatten()
    .and_then(|cwd| crate::worktree::Snapshot::take(Path::new(cwd)));
    let action = {
        let mut guard = lock(state);
        if let (Some(snapshot), Some(item)) = (snapshot, params["itemId"].as_str()) {
            guard
                .translator
                .keep_command_snapshot(item.to_string(), snapshot);
        }
        guard.translator.translate_request(id, method, params)
    };
    match action {
        RequestAction::AutoRespond { rpc_id, result } => {
            let _ = process.respond(&rpc_id, result);
        }
        RequestAction::EmitEvents(events) => {
            for ev in events {
                let _ = events_tx.unbounded_send(ev);
            }
        }
    }
}

pub(in crate::model::factory) fn spawn_limits_fetch(
    process: Arc<AppServerProcess>,
    state: Arc<Mutex<ConnectionState>>,
    events_tx: async_mpsc::UnboundedSender<AgentEvent>,
    force: bool,
) {
    {
        let mut guard = lock(&state);
        if !force
            && guard
                .last_limits_fetch
                .is_some_and(|at| at.elapsed() < LIMITS_COOLDOWN)
        {
            return;
        }
        guard.last_limits_fetch = Some(Instant::now());
    }
    let _ = thread::Builder::new()
        .name("codex-limits".into())
        .spawn(move || {
            if let Ok(Ok(val)) = process.request_sync(
                "account/rateLimits/read",
                rate_limits_read_params(),
                Duration::from_secs(15),
            ) && let Some(limits) = parse_rate_limits(&val)
            {
                let _ = events_tx.unbounded_send(AgentEvent::LimitsUpdated(limits));
            }
        });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_prompt_names_a_chat_by_its_first_line() {
        assert_eq!(
            prompt_title("  \n Fix the login bug\nDetails…"),
            Some("Fix the login bug".into())
        );
        assert_eq!(prompt_title(" \n\t"), None);
        let long = "слово ".repeat(40);
        let title = prompt_title(&long).unwrap();
        assert!(title.ends_with('…'));
        assert_eq!(title.chars().count(), PROMPT_TITLE_CHARS + 1);
    }
}
