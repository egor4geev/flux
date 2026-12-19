//! A live session's commands to the agent: prompts, config options, the agent's own requests
//! and the refresh of the usage limits.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::factory::{AgentError, AgentEvent};
use flux_agent::types::{MessageLifecycle, UserInput};
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;
use serde_json::{Value, json};

use crate::model::factory::ConnectionState;
use crate::process::{AcpProcess, lock};
use crate::protocol::{parse_prompt_result, prompt_params, set_config_option_params};
use crate::translate::RequestAction;
use crate::usage::fetch_agy_usage;

/// How long a finished prompt waits for the event loop to take in the text sent before its answer.
const PROMPT_BARRIER_WAIT: Duration = Duration::from_secs(2);

/// Minimum interval between automatic `agy -p /usage` refreshes inside a live session.
const LIMITS_COOLDOWN: Duration = Duration::from_secs(60);

#[allow(clippy::too_many_arguments)]
pub(in crate::model::factory) fn dispatch_prompt(
    process: &Arc<AcpProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    cli_path: &Path,
    proxy: &flux_agent::ProxyConfig,
    antigravity_cli: bool,
    session_id: &str,
    uuid: String,
    input: UserInput,
) -> Result<(), AgentError> {
    // Recorded before it goes out: `agy` ends the turn this prompt steers at once (`PROTOCOL.md`
    // §4.3), and that answer has to find this prompt active, or the turn would read as finished.
    let req_id = process.next_request_id();
    lock(state).translator.note_prompt_sent(req_id);
    let rx = match process.request_with_id(
        req_id,
        "session/prompt",
        prompt_params(session_id, &input),
    ) {
        Ok(rx) => rx,
        Err(err) => {
            lock(state).translator.forget_prompt(req_id);
            return Err(err);
        }
    };
    let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
        uuid: uuid.clone(),
        state: MessageLifecycle::Started,
    });

    let process = process.clone();
    let state = state.clone();
    let events_tx = events_tx.clone();
    let cli_path = cli_path.to_path_buf();
    let proxy = proxy.clone();
    thread::Builder::new()
        .name("acp-prompt".into())
        .spawn(move || {
            let outcome = match block_on(rx) {
                Ok(Ok(val)) => Ok(parse_prompt_result(&val)),
                Ok(Err(rpc)) => Err(rpc.to_string()),
                Err(_) => Err("ACP process closed before finishing the turn".into()),
            };
            // The turn's last text, sent right before this answer, is still on its way through the
            // event loop: the turn ends after it.
            process.barrier(PROMPT_BARRIER_WAIT);
            let lifecycle = match &outcome {
                Ok(done) if done.stop_reason == "cancelled" => MessageLifecycle::Cancelled,
                _ => MessageLifecycle::Completed,
            };
            let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                uuid,
                state: lifecycle,
            });
            let events = lock(&state)
                .translator
                .translate_prompt_finished(req_id, outcome);
            let finished = !events.is_empty();
            for ev in events {
                let _ = events_tx.unbounded_send(ev);
            }
            if finished && antigravity_cli {
                spawn_limits_fetch(cli_path, proxy, state, events_tx, false);
            }
        })
        .map_err(AgentError::Io)?;
    Ok(())
}

pub(in crate::model::factory) fn dispatch_config_option(
    process: &Arc<AcpProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    session_id: &str,
    config_id: &str,
    value: &str,
) -> Result<(), AgentError> {
    let (_, rx) = process.request(
        "session/set_config_option",
        set_config_option_params(session_id, config_id, value),
    )?;
    let state = state.clone();
    let events_tx = events_tx.clone();
    let _ = thread::Builder::new()
        .name("acp-config".into())
        .spawn(move || {
            if let Ok(Ok(res)) = block_on(rx) {
                let updates = lock(&state).translator.translate_config_options(&res);
                for ev in updates {
                    let _ = events_tx.unbounded_send(ev);
                }
            }
        });
    Ok(())
}

pub(in crate::model::factory) fn handle_agent_request(
    process: &Arc<AcpProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    id: Value,
    method: &str,
    params: &Value,
) {
    let action = match method {
        "session/request_permission" => lock(state).translator.translate_permission(id, params),
        "elicitation/create" => lock(state).translator.translate_elicitation(id, params),
        _ => {
            let _ = process.respond_error(&id, -32601, &format!("Unsupported method: {method}"));
            return;
        }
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
    cli_path: PathBuf,
    proxy: flux_agent::ProxyConfig,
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
        .name("acp-limits".into())
        .spawn(move || {
            if let Ok(Some(limits)) = fetch_agy_usage(&cli_path, &proxy) {
                let _ = events_tx.unbounded_send(AgentEvent::LimitsUpdated(limits));
            }
        });
}

#[allow(dead_code)]
fn _unused_json_helper() -> Value {
    json!({})
}
