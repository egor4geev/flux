//! The handshake of a live session (`initialize`, then a new, loaded or resumed session) and
//! the commands queued meanwhile.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flux_agent::factory::AgentEvent;
use flux_agent::types::MessageLifecycle;
use futures::channel::mpsc as async_mpsc;

use crate::model::factory::{
    ConnectionState, INIT_TIMEOUT, LOAD_TIMEOUT, QueuedCommand, RPC_TIMEOUT,
    dispatch_config_option, dispatch_prompt, spawn_limits_fetch,
};
use crate::process::{AcpProcess, lock};
use crate::protocol::{
    McpServerEntry, initialize_params, parse_initialize, parse_session_result, session_load_params,
    session_new_params, session_resume_params, set_config_option_params,
};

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
    let init = match process.request_sync(
        "initialize",
        initialize_params(env!("CARGO_PKG_VERSION")),
        INIT_TIMEOUT,
    ) {
        Ok(Ok(value)) => parse_initialize(&value),
        Ok(Err(rpc)) => return fail_handshake(state, events_tx, rpc.to_string()),
        Err(err) => return fail_handshake(state, events_tx, err.to_string()),
    };

    let session_res = match resume_id {
        Some(id) if init.resume_session => process.request_sync(
            "session/resume",
            session_resume_params(id, cwd, mcp_servers),
            RPC_TIMEOUT,
        ),
        Some(id) if init.load_session => process.request_sync(
            "session/load",
            session_load_params(id, cwd, mcp_servers),
            LOAD_TIMEOUT,
        ),
        _ => process.request_sync(
            "session/new",
            session_new_params(cwd, mcp_servers, additional_dirs, system_prompt_append),
            RPC_TIMEOUT,
        ),
    };

    let parsed = match session_res {
        Ok(Ok(value)) => parse_session_result(&value),
        Ok(Err(rpc)) => return fail_handshake(state, events_tx, rpc.to_string()),
        Err(err) => return fail_handshake(state, events_tx, err.to_string()),
    };

    let session_id = parsed.session_id.clone();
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
    loop {
        let queued = {
            let mut guard = lock(state);
            if guard.queued.is_empty() {
                guard.session_id = Some(session_id.clone());
                break;
            }
            std::mem::take(&mut guard.queued)
        };
        dispatch_queued(
            process,
            state,
            events_tx,
            cli_path,
            proxy,
            antigravity_cli,
            &session_id,
            queued,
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

/// Sends the commands queued while handshaking, in order.
#[allow(clippy::too_many_arguments)]
fn dispatch_queued(
    process: &Arc<AcpProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    cli_path: &Path,
    proxy: &flux_agent::ProxyConfig,
    antigravity_cli: bool,
    session_id: &str,
    queued: Vec<QueuedCommand>,
) {
    let session_id = session_id.to_string();
    for cmd in queued {
        match cmd {
            QueuedCommand::SetMode(mode) => {
                let _ =
                    dispatch_config_option(process, state, events_tx, &session_id, "mode", &mode);
            }
            QueuedCommand::SetModel(model) => {
                let _ =
                    dispatch_config_option(process, state, events_tx, &session_id, "model", &model);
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
