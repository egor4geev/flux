//! A message's way to a turn of Codex, and Stop on that way: a message stopped before its turn
//! began never runs, one whose turn just began is interrupted by its number.

use std::sync::{Arc, Mutex};
use std::thread;
use std::time::Duration;

use flux_agent::factory::{AgentError, AgentEvent};
use flux_agent::types::{MessageLifecycle, Priority, UserInput};
use futures::channel::mpsc as async_mpsc;

use crate::model::factory::{ConnectionState, RPC_TIMEOUT};
use crate::process::{AppServerProcess, lock};
use crate::protocol::{
    sandbox_policy_json, turn_interrupt_params, turn_start_params, turn_steer_params,
};

/// How long Codex has to answer one `turn/interrupt`.
const INTERRUPT_TIMEOUT: Duration = Duration::from_secs(2);

/// A refused or unanswered `turn/interrupt` is sent again this many times in all, while its turn
/// runs. Then the session ends the process.
const INTERRUPT_ATTEMPTS: usize = 4;

const INTERRUPT_PAUSE: Duration = Duration::from_millis(300);

/// Sends `input` off the UI thread. `stops` comes from `begin_send`, called under the lock the
/// message was taken for sending: a Stop pressed after that cancels it.
pub(in crate::model::factory) fn dispatch_send(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    thread_id: String,
    uuid: String,
    input: UserInput,
    stops: u64,
) -> Result<(), AgentError> {
    let (process, events) = (process.clone(), events_tx.clone());
    let shared = state.clone();
    thread::Builder::new()
        .name("codex-turn".into())
        .spawn(move || {
            let outcome = send(&process, &shared, &thread_id, &input, stops);
            let (stopped, idle) = {
                let mut guard = lock(&shared);
                guard.translator.end_send();
                let stopped = guard.translator.was_stopped(stops);
                (stopped, guard.translator.is_free())
            };
            match outcome {
                Ok(started) => {
                    let lifecycle = match started {
                        true => MessageLifecycle::Started,
                        false => MessageLifecycle::Cancelled,
                    };
                    let _ = events.unbounded_send(AgentEvent::UserLifecycle {
                        uuid,
                        state: lifecycle,
                    });
                    if !started && idle {
                        report_stopped(&events);
                    }
                }
                Err(_) if stopped => {
                    let _ = events.unbounded_send(AgentEvent::UserLifecycle {
                        uuid,
                        state: MessageLifecycle::Cancelled,
                    });
                    if idle {
                        report_stopped(&events);
                    }
                }
                Err(message) => report_turn_start_error(&events, uuid, message),
            }
        })
        .map_err(|err| {
            lock(state).translator.end_send();
            AgentError::Io(err)
        })?;
    Ok(())
}

/// Steers the running turn with the message or starts a turn. `Ok(false)` — Stop came first.
fn send(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    thread_id: &str,
    input: &UserInput,
    stops: u64,
) -> Result<bool, String> {
    let active = {
        let guard = lock(state);
        if guard.translator.was_stopped(stops) {
            return Ok(false);
        }
        guard.translator.active_turn_id().map(str::to_string)
    };
    if let Some(turn_id) = active {
        if input.priority == Some(Priority::Now) {
            lock(state).translator.begin_turn();
            let _ = process.request_sync(
                "turn/interrupt",
                turn_interrupt_params(thread_id, &turn_id),
                Duration::from_secs(5),
            );
        } else {
            match process.request_sync(
                "turn/steer",
                turn_steer_params(thread_id, &turn_id, input),
                RPC_TIMEOUT,
            ) {
                Ok(Ok(_)) => return Ok(true),
                // Inactive turn race (`PROTOCOL.md`): fall through to `turn/start`.
                Ok(Err(rpc)) if rpc.code == -32600 => {}
                Ok(Err(rpc)) => return Err(rpc.to_string()),
                Err(err) => return Err(err.to_string()),
            }
        }
    }
    let params = {
        let mut guard = lock(state);
        if guard.translator.was_stopped(stops) {
            return Ok(false);
        }
        guard.translator.begin_turn();
        let (sandbox, approval) = guard
            .policy
            .effective_sandbox_and_approval(&guard.active_mode);
        turn_start_params(
            thread_id,
            input,
            guard.active_model.as_deref(),
            guard.active_effort.as_deref(),
            Some(approval),
            Some(&sandbox_policy_json(sandbox, &guard.policy.additional_dirs)),
            None,
        )
    };
    let answer = process
        .request_sync("turn/start", params, RPC_TIMEOUT)
        .map_err(|err| err.to_string())?
        .map_err(|rpc| rpc.to_string())?;
    if let Some(turn_id) = answer["turn"]["id"].as_str().filter(|id| !id.is_empty()) {
        let interrupt = {
            let mut guard = lock(state);
            guard.translator.confirm_turn(turn_id) && guard.translator.was_stopped(stops)
        };
        if interrupt {
            interrupt_turn(process, state, thread_id, turn_id);
        }
    }
    Ok(true)
}

/// Asks Codex to end the turn until it agrees or the turn is over. Blocks: not for the UI thread.
pub(in crate::model::factory) fn interrupt_turn(
    process: &AppServerProcess,
    state: &Mutex<ConnectionState>,
    thread_id: &str,
    turn_id: &str,
) {
    let mut failure = String::new();
    for _ in 0..INTERRUPT_ATTEMPTS {
        if lock(state).translator.active_turn_id() != Some(turn_id) {
            return;
        }
        failure = match process.request_sync(
            "turn/interrupt",
            turn_interrupt_params(thread_id, turn_id),
            INTERRUPT_TIMEOUT,
        ) {
            Ok(Ok(_)) => return,
            Ok(Err(rpc)) => rpc.to_string(),
            Err(AgentError::Timeout(err)) => err,
            // The process is gone, and the turn with it.
            Err(_) => return,
        };
        thread::sleep(INTERRUPT_PAUSE);
    }
    eprintln!("flux: Codex didn't take the interrupt: {failure}");
}

/// The messages were stopped before any turn began: the chat is free again.
pub(in crate::model::factory) fn report_stopped(
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
) {
    let _ = events_tx.unbounded_send(AgentEvent::Interrupted);
    let _ = events_tx.unbounded_send(AgentEvent::Idle);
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
