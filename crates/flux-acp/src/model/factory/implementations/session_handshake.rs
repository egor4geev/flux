//! The handshake of a live session (`initialize`, then a new, loaded or resumed session) and
//! the commands queued meanwhile.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flux_agent::Notice;
use flux_agent::factory::AgentEvent;
use flux_agent::types::MessageLifecycle;
use futures::channel::mpsc as async_mpsc;

use crate::model::factory::{
    ConnectionState, QueuedCommand, dispatch_config_option, dispatch_prompt, spawn_limits_fetch,
};
use crate::process::{AcpProcess, lock};
use crate::protocol::{McpServerEntry, set_config_option_params};
use crate::services::factory::open_session;

#[allow(clippy::too_many_arguments)]
pub(in crate::model::factory) fn run_handshake(
    process: &Arc<AcpProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    cli_path: &Path,
    proxy: &flux_agent::ProxyConfig,
    antigravity_cli: bool,
    cwd: &Path,
    resume_id: Option<&str>,
    mcp_servers: &[McpServerEntry],
    additional_dirs: &[PathBuf],
    desired_model: Option<&str>,
    desired_effort: Option<&str>,
    desired_mode: Option<&str>,
    system_prompt_append: Option<&str>,
) {
    let (init, parsed, lost) = match open_session(
        process,
        cwd,
        resume_id,
        mcp_servers,
        additional_dirs,
        system_prompt_append,
        || may_start_anew(state),
    ) {
        Ok(opened) => opened,
        Err(message) => return fail_handshake(state, events_tx, message),
    };

    let session_id = parsed.session_id.clone();
    if lost {
        let _ = events_tx.unbounded_send(conversation_lost());
    }
    let ready = lock(state).translator.translate_ready(&init, &parsed);
    let _ = events_tx.unbounded_send(ready);

    // In bypass-permissions mode, reflect it in the session state without sending an unknown mode
    // ID to `session/set_config_option`. The translator's flag holds the latest choice: it starts
    // as the session's mode and follows `set_mode`, even one made during the handshake.
    let bypass_active = lock(state).translator.bypass_permissions();
    if bypass_active {
        let _ = events_tx.unbounded_send(AgentEvent::ConfigUpdated {
            models: None,
            modes: None,
            efforts: None,
            current_model: None,
            current_mode: Some(crate::protocol::BYPASS_PERMISSIONS_MODE_ID.into()),
            current_effort: None,
        });
    }

    // Apply initial model / effort / mode requested before handshake.
    // Never Bypass's own id, which the agent doesn't know: a switch away from it during the
    // handshake was queued and goes out below.
    let mode_to_send = desired_mode.filter(|mode| {
        !bypass_active
            && crate::protocol::mode_role_from_id(mode) != flux_agent::ModeRole::BypassPermissions
    });
    for (config_id, desired, current) in [
        (
            "model",
            desired_model,
            parsed.config.current_model.as_deref(),
        ),
        (
            "thought_level",
            desired_effort,
            parsed.config.current_effort.as_deref(),
        ),
        ("mode", mode_to_send, parsed.config.current_mode.as_deref()),
    ] {
        if let Some(value) = desired.filter(|v| !v.is_empty())
            && current != Some(value)
            && let Ok(Ok(res)) = process.request_sync(
                "session/set_config_option",
                set_config_option_params(&session_id, config_id, value),
                Duration::from_secs(10),
            )
        {
            let updates = lock(state).translator.translate_config_options(&res);
            for ev in updates {
                let _ = events_tx.unbounded_send(ev);
            }
        }
    }

    // Drain the commands queued while handshaking (lazy-start first send!), then mark the session
    // ready: the session id is published under the same lock the queue is found empty under, so a
    // command sent meanwhile queues behind the earlier ones instead of overtaking them.
    while let Some(command) = next_queued(process, state, &session_id) {
        dispatch_queued(
            process,
            state,
            events_tx,
            cli_path,
            proxy,
            antigravity_cli,
            &session_id,
            command,
        );
    }

    // Fetch subscription limits quietly in the background now that we know we are authenticated.
    if antigravity_cli {
        spawn_limits_fetch(
            cli_path.to_path_buf(),
            proxy.clone(),
            state.clone(),
            events_tx.clone(),
            false,
        );
    }
}

/// The conversation can't be continued, a new one was started for the message that waits. Flux
/// words it by its level.
fn conversation_lost() -> AgentEvent {
    AgentEvent::Notice(Notice::Info {
        level: "conversation_lost".into(),
        text: "The saved conversation couldn't be continued. A new one was started.".into(),
    })
}

/// Whether a new conversation may take the place of one that can't be continued: a message waits,
/// and nothing the agent has saved is left behind.
fn may_start_anew(state: &Mutex<ConnectionState>) -> bool {
    let send = |command: &QueuedCommand| matches!(command, QueuedCommand::Send { .. });
    let state = lock(state);
    state.may_be_unsaved && state.queued.iter().any(send)
}

/// The next command queued while handshaking. A Stop pressed while a prompt was being written goes
/// out first: the agent has to know the prompt to cancel it. With nothing queued the session is
/// marked ready under the same lock.
fn next_queued(
    process: &Arc<AcpProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    session_id: &str,
) -> Option<QueuedCommand> {
    let mut guard = lock(state);
    guard.writing_prompt = false;
    while std::mem::take(&mut guard.cancel_after_write) {
        drop(guard);
        let _ = process.notify(
            "session/cancel",
            crate::protocol::session_cancel_params(session_id),
        );
        guard = lock(state);
    }
    if guard.queued.is_empty() {
        guard.session_id = Some(session_id.to_owned());
        return None;
    }
    let command = guard.queued.remove(0);
    guard.writing_prompt = matches!(command, QueuedCommand::Send { .. });
    Some(command)
}

/// Sends one command queued while handshaking.
#[allow(clippy::too_many_arguments)]
fn dispatch_queued(
    process: &Arc<AcpProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    cli_path: &Path,
    proxy: &flux_agent::ProxyConfig,
    antigravity_cli: bool,
    session_id: &str,
    cmd: QueuedCommand,
) {
    let session_id = session_id.to_string();
    match cmd {
        QueuedCommand::SetMode(mode) => {
            let _ = dispatch_config_option(process, state, events_tx, &session_id, "mode", &mode);
        }
        QueuedCommand::SetModel(model) => {
            let _ = dispatch_config_option(process, state, events_tx, &session_id, "model", &model);
        }
        QueuedCommand::SetEffort(effort) => {
            let _ = dispatch_config_option(
                process,
                state,
                events_tx,
                &session_id,
                "thought_level",
                &effort,
            );
        }
        QueuedCommand::Send { uuid, input } => {
            if dispatch_prompt(
                process,
                state,
                events_tx,
                cli_path,
                proxy,
                antigravity_cli,
                &session_id,
                uuid.clone(),
                input,
            )
            .is_err()
            {
                let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                    uuid,
                    state: MessageLifecycle::Cancelled,
                });
            }
        }
    }
}

fn fail_handshake(
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    message: String,
) {
    let mut guard = lock(state);
    guard.init_failed = true;
    for cmd in guard.queued.drain(..) {
        if let QueuedCommand::Send { uuid, .. } = cmd {
            let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                uuid,
                state: MessageLifecycle::Cancelled,
            });
        }
    }
    let _ = events_tx.unbounded_send(AgentEvent::Notice(flux_agent::Notice::Error {
        kind: "acp_init_failed".into(),
        text: message,
    }));
    let _ = events_tx.unbounded_send(AgentEvent::Idle);
}
