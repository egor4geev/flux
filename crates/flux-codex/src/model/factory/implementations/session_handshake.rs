//! The handshake of a live session (`initialize`, the catalog, a new or resumed thread) and
//! the commands queued meanwhile.

use std::path::Path;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use flux_agent::Notice;
use flux_agent::factory::{AgentError, AgentEvent};
use flux_agent::mcp_bridge::McpServerEntry;
use flux_agent::types::{MessageLifecycle, ModelOption, SlashCommand};
use futures::channel::mpsc as async_mpsc;
use serde_json::Value;

use crate::model::factory::{
    ConnectionState, QueuedCommand, RPC_TIMEOUT, SessionPolicy, dispatch_rename, dispatch_send,
    spawn_limits_fetch,
};
use crate::private::{PrivateSession, apply_thread_config};
use crate::process::{AppServerProcess, RpcError, lock};
use crate::protocol::{
    AccountInfo, ThreadConfigParams, account_read_params, codex_default_modes,
    collect_efforts_from_models, initialize_params, model_list_params, parse_account,
    parse_initialize, parse_model_list, parse_skills_list, parse_thread_metadata,
    skills_list_params, thread_resume_params, thread_start_params,
};

// --- Background helpers ---

const INIT_TIMEOUT: Duration = Duration::from_secs(20);

const MAX_CATALOG_PAGES: usize = 10;

pub(in crate::model::factory) fn run_initialize(
    process: &AppServerProcess,
) -> Result<crate::protocol::InitializeResult, AgentError> {
    let val = process
        .request_sync(
            "initialize",
            initialize_params(env!("CARGO_PKG_VERSION"), false),
            INIT_TIMEOUT,
        )?
        .map_err(rpc_to_agent_error)?;
    process.notify("initialized", Value::Null)?;
    Ok(parse_initialize(&val))
}

pub(in crate::model::factory) fn fetch_all_models(
    process: &AppServerProcess,
) -> (Vec<ModelOption>, Option<String>) {
    let mut models = Vec::new();
    let mut default_model = None;
    let mut cursor: Option<String> = None;

    for _ in 0..MAX_CATALOG_PAGES {
        let Ok(Ok(val)) = process.request_sync(
            "model/list",
            model_list_params(cursor.as_deref()),
            Duration::from_secs(15),
        ) else {
            break;
        };
        let page = parse_model_list(&val);
        if default_model.is_none() {
            default_model = page.default_model;
        }
        models.extend(page.models);
        cursor = page.next_cursor;
        if cursor.is_none() {
            break;
        }
    }
    if default_model.is_none() {
        default_model = models.first().map(|m| m.id.clone());
    }
    (models, default_model)
}

pub(in crate::model::factory) fn fetch_skills(
    process: &AppServerProcess,
    cwd: &Path,
) -> Vec<SlashCommand> {
    match process.request_sync(
        "skills/list",
        skills_list_params(cwd),
        Duration::from_secs(10),
    ) {
        Ok(Ok(val)) => parse_skills_list(&val),
        _ => Vec::new(),
    }
}

#[allow(clippy::too_many_arguments)]
pub(in crate::model::factory) fn run_handshake(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    cwd: &Path,
    resume_id: Option<&str>,
    developer_instructions: Option<&str>,
    mcp_server: Option<&McpServerEntry>,
    private: Option<&PrivateSession>,
) {
    let init = match run_initialize(process) {
        Ok(init) => init,
        Err(err) => return fail_handshake(state, events_tx, err.to_string()),
    };
    lock(state)
        .translator
        .set_codex_home(init.codex_home.clone());
    if let Some(private) = private {
        private.record_codex_home(init.codex_home.as_deref());
    }

    let account: AccountInfo =
        match process.request_sync("account/read", account_read_params(false), RPC_TIMEOUT) {
            Ok(Ok(val)) => parse_account(&val),
            Ok(Err(rpc)) => return fail_handshake(state, events_tx, rpc.to_string()),
            Err(err) => return fail_handshake(state, events_tx, err.to_string()),
        };

    if !account.authenticated {
        return fail_handshake(
            state,
            events_tx,
            "Sign in to ChatGPT first (codex login).".to_string(),
        );
    }

    let (models, default_model) = fetch_all_models(process);
    let efforts = collect_efforts_from_models(&models);
    let commands = fetch_skills(process, cwd);

    let (desired_model, desired_effort, active_mode, policy) = {
        let guard = lock(state);
        (
            guard.active_model.clone(),
            guard.active_effort.clone(),
            guard.active_mode.clone(),
            guard.policy.clone(),
        )
    };
    let open_thread = |resume_id| {
        start_or_resume_thread(
            process,
            resume_id,
            cwd,
            desired_model.as_deref(),
            &active_mode,
            &policy,
            developer_instructions,
            mcp_server,
            private.is_some(),
        )
    };
    let (thread_res, lost) = open_or_replace(state, resume_id, open_thread);
    let meta = match thread_res {
        Ok(Ok(val)) => parse_thread_metadata(&val),
        Ok(Err(rpc)) => return fail_handshake(state, events_tx, rpc.to_string()),
        Err(err) => return fail_handshake(state, events_tx, err.to_string()),
    };

    if meta.thread_id.is_empty() {
        return fail_handshake(state, events_tx, "Codex returned empty thread id".into());
    }
    if lost {
        let _ = events_tx.unbounded_send(conversation_lost());
    }

    let thread_id = meta.thread_id.clone();
    if let Some(private) = private {
        private.record_thread(&thread_id);
    }
    let current_model = desired_model.or(meta.model).or(default_model);
    let current_effort = desired_effort.or(meta.effort);
    {
        let mut guard = lock(state);
        guard.translator.set_main_thread_id(&thread_id);
        if guard.active_model.is_none() {
            guard.active_model = current_model.clone();
        }
        if guard.active_effort.is_none() {
            guard.active_effort = current_effort.clone();
        }
    }

    let _ = events_tx.unbounded_send(AgentEvent::Ready {
        session_id: Some(thread_id.clone()),
        version: init.cli_version,
        account: account.email.clone(),
        tier: account.tier_label(),
        models,
        modes: codex_default_modes(),
        efforts,
        current_model,
        current_mode: Some(active_mode),
        current_effort,
        commands,
    });

    if let Some(title) = meta.title {
        lock(state).titled = true;
        let _ = events_tx.unbounded_send(AgentEvent::TitleUpdated(title));
    }

    // Drain commands queued while handshaking, then publish `thread_id` under the same lock so
    // concurrent sends cannot overtake queued ones.
    while let Some((command, stops)) = next_queued(state, &thread_id) {
        match command {
            QueuedCommand::Rename(title) => {
                dispatch_rename(process, events_tx, thread_id.clone(), title);
            }
            QueuedCommand::Send { uuid, input } => {
                let (id, message) = (thread_id.clone(), uuid.clone());
                if dispatch_send(process, state, events_tx, id, message, input, stops).is_err() {
                    let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                        uuid,
                        state: MessageLifecycle::Cancelled,
                    });
                }
            }
        }
    }

    spawn_limits_fetch(process.clone(), state.clone(), events_tx.clone(), false);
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
/// and nothing Codex has saved is left behind.
fn may_start_anew(state: &Mutex<ConnectionState>) -> bool {
    let send = |command: &QueuedCommand| matches!(command, QueuedCommand::Send { .. });
    let state = lock(state);
    state.may_be_unsaved && state.queued.iter().any(send)
}

/// The next command that waited for the handshake, with the count of Stops it leaves under. The
/// queue empty, the session becomes ready.
fn next_queued(state: &Mutex<ConnectionState>, thread_id: &str) -> Option<(QueuedCommand, u64)> {
    let mut guard = lock(state);
    if guard.queued.is_empty() {
        guard.thread_id = Some(thread_id.to_string());
        return None;
    }
    let command = guard.queued.remove(0);
    let stops = match &command {
        QueuedCommand::Send { .. } => guard.translator.begin_send(),
        QueuedCommand::Rename(_) => 0,
    };
    Some((command, stops))
}

/// Opens the thread `resume_id`, or a new one. One that can't be continued gives way to a new one
/// when it may ([`may_start_anew`]); the `bool` says so.
fn open_or_replace<'a>(
    state: &Mutex<ConnectionState>,
    resume_id: Option<&'a str>,
    open_thread: impl Fn(Option<&'a str>) -> Result<Result<Value, RpcError>, AgentError>,
) -> (Result<Result<Value, RpcError>, AgentError>, bool) {
    let opened = open_thread(resume_id);
    match &opened {
        Ok(Err(rpc)) if resume_id.is_some() && !rpc.is_auth_required() && may_start_anew(state) => {
            eprintln!("flux: Codex can't continue the conversation: {rpc}");
            (open_thread(None), true)
        }
        _ => (opened, false),
    }
}

#[allow(clippy::too_many_arguments)]
fn start_or_resume_thread(
    process: &AppServerProcess,
    resume_id: Option<&str>,
    cwd: &Path,
    model: Option<&str>,
    active_mode: &str,
    policy: &SessionPolicy,
    developer_instructions: Option<&str>,
    mcp_server: Option<&McpServerEntry>,
    ephemeral: bool,
) -> Result<Result<Value, RpcError>, AgentError> {
    let (sandbox, approval_policy) = policy.effective_sandbox_and_approval(active_mode);
    let thread_cfg = ThreadConfigParams {
        cwd,
        ephemeral,
        model,
        sandbox,
        approval_policy,
        developer_instructions,
        mcp_server,
        additional_dirs: &policy.additional_dirs,
        image_generation: policy.image_generation,
        request_user_input_in_default_mode: !policy.strip_user_extra_args,
    };
    match resume_id {
        Some(id) => process.request_sync(
            "thread/resume",
            thread_resume_params(id, &thread_cfg),
            RPC_TIMEOUT,
        ),
        None => {
            let mut params = thread_start_params(&thread_cfg);
            if ephemeral {
                apply_thread_config(&mut params);
            }
            process.request_sync("thread/start", params, RPC_TIMEOUT)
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
    let _ = events_tx.unbounded_send(AgentEvent::Notice(Notice::Error {
        kind: "codex_init_failed".into(),
        text: message,
    }));
    let _ = events_tx.unbounded_send(AgentEvent::Idle);
}

/// Why a saved conversation can't be read.
pub(in crate::model::factory) fn thread_read_error(rpc: RpcError) -> AgentError {
    match rpc.is_missing_thread() {
        true => AgentError::NoConversation(rpc.to_string()),
        false => rpc_to_agent_error(rpc),
    }
}

pub(in crate::model::factory) fn rpc_to_agent_error(rpc: RpcError) -> AgentError {
    if rpc.is_auth_required() {
        AgentError::AuthRequired
    } else {
        AgentError::Protocol(rpc.to_string())
    }
}
