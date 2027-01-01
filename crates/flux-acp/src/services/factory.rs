//! Process exchanges for the ACP factory, including the opening of a live session.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::config::AgentSettings;
use flux_agent::factory::{AgentError, AgentStatus};
use flux_agent::session::{SavedSession, Session};
use flux_agent::types::{AgentId, UserInput};
use futures::channel::mpsc as async_mpsc;

use crate::cli::Cli;
use crate::model::factory::AcpProfile;
use crate::process::{AcpProcess, ProcessEvent, SpawnOptions, recv_with_timeout, safe_cwd};
use crate::protocol::{
    InitializeResult, McpServerEntry, SessionResult, filter_sessions_for_cwd,
    group_models_from_ids, initialize_params, parse_initialize, parse_session_list,
    parse_session_result, prompt_params, session_cancel_params, session_close_params,
    session_list_params, session_load_params, session_new_params, session_resume_params,
    set_config_option_params,
};
use crate::translate::AcpTranslator;

const INIT_TIMEOUT: Duration = Duration::from_secs(20);

const RPC_TIMEOUT: Duration = Duration::from_secs(30);

const LOAD_TIMEOUT: Duration = Duration::from_secs(30);

const ASK_TIMEOUT: Duration = Duration::from_secs(60);

/// Fast models preferred for one-shot utility prompts (e.g. commit message generation).
const GEMINI_FAST_MODELS: [&str; 4] = [
    "gemini-4-hydrogen-low",
    "gemini-3.8-flash-low",
    "gemini-4-hydrogen-medium",
    "gemini-4-argon-low",
];

/// Finds the running executable for the default MCP bridge at session startup.
pub(crate) fn current_bridge_command() -> Option<(String, Vec<String>)> {
    std::env::current_exe()
        .ok()
        .map(|exe| (exe.to_string_lossy().into_owned(), Vec::new()))
}

/// Checks the executable, authentication and available models on the probe thread.
pub(crate) fn probe_agent(cli: Cli, settings: &AgentSettings, profile: &AcpProfile) -> AgentStatus {
    let version = match cli.version(&settings.proxy) {
        Ok(v) => v,
        Err(err) => return AgentStatus::Failed(err),
    };

    // Spawn a short-lived ACP server and call `initialize` + `session/list` (`{}`):
    // checks authentication WITHOUT creating an empty saved conversation (`PROTOCOL.md` §0.3).
    let cwd = flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"));
    let spawn = SpawnOptions {
        program: cli.path.clone(),
        args: profile.acp_args.clone(),
        cwd: safe_cwd(&cwd),
        proxy: settings.proxy.clone(),
        extra_env: Vec::new(),
    };
    let (process, _events) = match AcpProcess::spawn(&spawn) {
        Ok(started) => started,
        Err(err) => return AgentStatus::Failed(err.to_string()),
    };

    let init = match process.request_sync(
        "initialize",
        initialize_params(env!("CARGO_PKG_VERSION")),
        INIT_TIMEOUT,
    ) {
        Ok(Ok(value)) => parse_initialize(&value),
        Ok(Err(rpc)) => {
            process.close();
            return AgentStatus::Failed(rpc.to_string());
        }
        Err(err) => {
            process.close();
            return AgentStatus::Failed(err.to_string());
        }
    };

    let auth_check = process.request_sync("session/list", session_list_params(None), RPC_TIMEOUT);
    process.close();

    match auth_check {
        Ok(Err(rpc)) if rpc.is_auth_required() => AgentStatus::SignedOut {
            executable: cli.path,
            version: init.agent_version.or(Some(version)),
            auth_methods: init.auth_methods,
        },
        Ok(Ok(_)) => {
            let models = if profile.antigravity_cli {
                cli.list_models(&settings.proxy)
                    .map(|raw| group_models_from_ids(&raw, &profile.default_efforts))
                    .unwrap_or_default()
            } else {
                Vec::new()
            };
            AgentStatus::Ready {
                executable: cli.path,
                version: init.agent_version.unwrap_or(version),
                account: None,
                tier: None,
                models,
                modes: profile.default_modes.clone(),
                efforts: profile.default_efforts.clone(),
            }
        }
        Ok(Err(rpc)) => AgentStatus::Failed(rpc.to_string()),
        Err(err) => AgentStatus::Failed(err.to_string()),
    }
}

/// Lists saved conversations for the requested directory on a short-lived server.
pub(crate) fn list_sessions(
    spawn: &SpawnOptions,
    cwd: &Path,
    agent_id: &str,
) -> Result<Vec<SavedSession>, AgentError> {
    let (process, _events) = AcpProcess::spawn(spawn)?;
    let res = (|| {
        process
            .request_sync(
                "initialize",
                initialize_params(env!("CARGO_PKG_VERSION")),
                INIT_TIMEOUT,
            )?
            .map_err(|rpc| AgentError::Protocol(rpc.to_string()))?;
        let list = process
            .request_sync("session/list", session_list_params(Some(cwd)), RPC_TIMEOUT)?
            .map_err(|rpc| {
                if rpc.is_auth_required() {
                    AgentError::AuthRequired
                } else {
                    AgentError::Protocol(rpc.to_string())
                }
            })?;
        let listed = parse_session_list(&list);
        Ok(filter_sessions_for_cwd(listed, cwd, agent_id))
    })();
    process.close();
    res
}

/// Replays the saved conversation on a temporary server and returns the restored session.
pub(crate) fn load_session(
    spawn: &SpawnOptions,
    cwd: &Path,
    session_id: &str,
    agent_id: &AgentId,
) -> Result<Session, AgentError> {
    let (process, mut proc_events) = AcpProcess::spawn(spawn)?;

    let init_val = process
        .request_sync(
            "initialize",
            initialize_params(env!("CARGO_PKG_VERSION")),
            INIT_TIMEOUT,
        )
        .and_then(|res| res.map_err(|rpc| AgentError::Protocol(rpc.to_string())));
    let init = match init_val {
        Ok(val) => parse_initialize(&val),
        Err(err) => {
            process.close();
            return Err(err);
        }
    };

    // Drain replayed `session/update` notifications concurrently while `session/load` runs.
    let (_, load_rx) =
        process.request("session/load", session_load_params(session_id, cwd, &[]))?;

    let mut session = Session::new(agent_id.clone(), cwd.to_path_buf());
    let mut translator = AcpTranslator::default();

    let load_res = match recv_with_timeout(load_rx, LOAD_TIMEOUT) {
        Some(Ok(Ok(val))) => Ok(val),
        Some(Ok(Err(rpc))) => Err(if rpc.is_auth_required() {
            AgentError::AuthRequired
        } else if rpc.is_not_found() {
            AgentError::NoConversation(rpc.to_string())
        } else {
            AgentError::Protocol(rpc.to_string())
        }),
        Some(Err(_)) => Err(AgentError::Protocol(
            "ACP closed during session/load".into(),
        )),
        None => Err(AgentError::Timeout("session/load timed out".into())),
    };

    // Drain all notifications that arrived before `session/load` returned (and any trailing
    // `session_info_update` / `usage_update` pushed right after).
    thread::sleep(Duration::from_millis(40));
    while let Ok(ev) = proc_events.try_recv() {
        if let ProcessEvent::Notification { method, params } = ev
            && method == "session/update"
        {
            for mapped in translator.translate_update(&params) {
                session.apply_event(mapped);
            }
        }
    }

    // Close session cleanly before tearing down the helper process.
    let _ = process.request_sync(
        "session/close",
        session_close_params(session_id),
        Duration::from_secs(5),
    );
    process.close();

    let result_val = load_res?;
    let parsed = parse_session_result(&result_val);
    let ready = translator.translate_ready(&init, &parsed);
    session.apply_event(ready);
    session.finish_restore();
    Ok(session)
}

/// Runs a single utility request and closes its temporary conversation on the caller’s thread.
pub(crate) fn ask(
    cli: &Cli,
    settings: &AgentSettings,
    profile: &AcpProfile,
    cwd: &Path,
    prompt: &str,
    model: Option<&str>,
    stop: &AtomicBool,
) -> Result<String, AgentError> {
    let spawn = SpawnOptions {
        program: cli.path.clone(),
        args: profile.acp_args.clone(),
        cwd: safe_cwd(cwd),
        proxy: settings.proxy.clone(),
        extra_env: Vec::new(),
    };
    let (process, mut proc_events) = AcpProcess::spawn(&spawn)?;

    let mut created_session_id: Option<String> = None;
    let outcome = (|| -> Result<String, AgentError> {
        process
            .request_sync(
                "initialize",
                initialize_params(env!("CARGO_PKG_VERSION")),
                INIT_TIMEOUT,
            )?
            .map_err(|rpc| AgentError::Protocol(rpc.to_string()))?;
        if stop.load(Ordering::Relaxed) {
            return Err(AgentError::Stopped);
        }

        let new_res = process
            .request_sync(
                "session/new",
                session_new_params(cwd, &[], &[], None),
                RPC_TIMEOUT,
            )?
            .map_err(|rpc| {
                if rpc.is_auth_required() {
                    AgentError::AuthRequired
                } else {
                    AgentError::Protocol(rpc.to_string())
                }
            })?;
        let parsed = parse_session_result(&new_res);
        let session_id = parsed.session_id.clone();
        created_session_id = Some(session_id.clone());

        // Pick requested model or fastest available model for short utility prompts.
        let chosen_model = model.map(str::to_string).or_else(|| {
            let raw_ids: Vec<&str> = new_res["models"]["availableModels"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|m| m["modelId"].as_str())
                .collect();
            GEMINI_FAST_MODELS
                .iter()
                .find(|&&cand| raw_ids.contains(&cand))
                .map(|&s| s.to_string())
        });
        if let Some(model_id) = chosen_model {
            let _ = process.request_sync(
                "session/set_config_option",
                set_config_option_params(&session_id, "model", &model_id),
                Duration::from_secs(10),
            );
        }
        if stop.load(Ordering::Relaxed) {
            return Err(AgentError::Stopped);
        }

        prompt_text(&process, &mut proc_events, &session_id, prompt, stop)
    })();

    if let Some(ref sid) = created_session_id {
        let _ = process.request_sync(
            "session/close",
            session_close_params(sid),
            Duration::from_secs(3),
        );
    }
    process.close();

    // Remove the temporary one-shot conversation so commit-message prompts don't clutter
    // the user's conversation history.
    if profile.antigravity_cli
        && let Some(ref sid) = created_session_id
    {
        let _ = cli.delete_conversation(sid, &settings.proxy);
    }

    outcome
}

/// Collects the one-shot reply on the same thread, handling cancellation and the deadline.
fn prompt_text(
    process: &AcpProcess,
    proc_events: &mut async_mpsc::UnboundedReceiver<ProcessEvent>,
    session_id: &str,
    prompt: &str,
    stop: &AtomicBool,
) -> Result<String, AgentError> {
    let input = UserInput {
        text: prompt.to_string(),
        images: Vec::new(),
        priority: None,
    };
    let (_, mut prompt_rx) =
        process.request("session/prompt", prompt_params(session_id, &input))?;

    let mut text = String::new();
    let deadline = Instant::now() + ASK_TIMEOUT;
    loop {
        while let Ok(ev) = proc_events.try_recv() {
            match ev {
                ProcessEvent::Notification { method, params } if method == "session/update" => {
                    let update = &params["update"];
                    if update["sessionUpdate"].as_str() == Some("agent_message_chunk")
                        && let Some(chunk) = update["content"]["text"].as_str()
                    {
                        text.push_str(chunk);
                    }
                }
                ProcessEvent::Request { id, method, .. } => {
                    // One-shot ask must never execute tools: deny/decline immediately.
                    if method == "session/request_permission" {
                        let _ =
                            process.respond(&id, crate::protocol::permission_cancelled_response());
                    } else if method == "elicitation/create" {
                        let _ =
                            process.respond(&id, crate::protocol::elicitation_decline_response());
                    }
                }
                ProcessEvent::Exited { .. } => break,
                ProcessEvent::Barrier(done) => {
                    let _ = done.send(());
                }
                _ => {}
            }
        }
        if stop.load(Ordering::Relaxed) {
            let _ = process.notify("session/cancel", session_cancel_params(session_id));
            return Err(AgentError::Stopped);
        }
        match prompt_rx.try_recv() {
            Ok(Some(Ok(_))) => {
                // Drain any final chunks that arrived right alongside the result.
                while let Ok(ProcessEvent::Notification { method, params }) = proc_events.try_recv()
                {
                    if method == "session/update" {
                        let update = &params["update"];
                        if update["sessionUpdate"].as_str() == Some("agent_message_chunk")
                            && let Some(chunk) = update["content"]["text"].as_str()
                        {
                            text.push_str(chunk);
                        }
                    }
                }
                return Ok(text.trim().to_string());
            }
            Ok(Some(Err(rpc))) => return Err(AgentError::Protocol(rpc.to_string())),
            Err(_) => return Err(AgentError::Protocol("ACP exited during ask".into())),
            Ok(None) => {
                if Instant::now() >= deadline {
                    let _ = process.notify("session/cancel", session_cancel_params(session_id));
                    return Err(AgentError::Timeout("ask timed out".into()));
                }
                thread::sleep(Duration::from_millis(20));
            }
        }
    }
}

/// Checks authentication before a quota query without creating a conversation.
pub(crate) fn probe_auth_only(
    cli: &Cli,
    settings: &AgentSettings,
    profile: &AcpProfile,
) -> Result<bool, AgentError> {
    let cwd = flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"));
    let spawn = SpawnOptions {
        program: cli.path.clone(),
        args: profile.acp_args.clone(),
        cwd: safe_cwd(&cwd),
        proxy: settings.proxy.clone(),
        extra_env: Vec::new(),
    };
    let (process, _events) = AcpProcess::spawn(&spawn)?;
    let res = (|| {
        process
            .request_sync(
                "initialize",
                initialize_params(env!("CARGO_PKG_VERSION")),
                INIT_TIMEOUT,
            )?
            .map_err(|rpc| AgentError::Protocol(rpc.to_string()))?;
        match process.request_sync("session/list", session_list_params(None), RPC_TIMEOUT)? {
            Ok(_) => Ok(true),
            Err(rpc) if rpc.is_auth_required() => Ok(false),
            Err(rpc) => Err(AgentError::Protocol(rpc.to_string())),
        }
    })();
    process.close();
    res
}

/// Initializes the live server and opens the session on the handshake thread. One that can't be
/// continued gives way to a new one when it `may_start_anew`; the `bool` says so.
pub(crate) fn open_session(
    process: &AcpProcess,
    cwd: &Path,
    resume_id: Option<&str>,
    mcp_servers: &[McpServerEntry],
    additional_dirs: &[PathBuf],
    system_prompt_append: Option<&str>,
    may_start_anew: impl Fn() -> bool,
) -> Result<(InitializeResult, SessionResult, bool), String> {
    let init = match process.request_sync(
        "initialize",
        initialize_params(env!("CARGO_PKG_VERSION")),
        INIT_TIMEOUT,
    ) {
        Ok(Ok(value)) => parse_initialize(&value),
        Ok(Err(rpc)) => return Err(rpc.to_string()),
        Err(err) => return Err(err.to_string()),
    };

    let start_new = || {
        process.request_sync(
            "session/new",
            session_new_params(cwd, mcp_servers, additional_dirs, system_prompt_append),
            RPC_TIMEOUT,
        )
    };
    let mut lost = false;
    let mut session_res = match resume_id {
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
        _ => {
            lost = resume_id.is_some();
            start_new()
        }
    };
    // An agent ended in its first turn may not have saved the conversation.
    if let Ok(Err(rpc)) = &session_res
        && resume_id.is_some()
        && !lost
        && !rpc.is_auth_required()
        && may_start_anew()
    {
        eprintln!("flux: the agent can't continue the conversation: {rpc}");
        lost = true;
        session_res = start_new();
    }

    let parsed = match session_res {
        Ok(Ok(value)) => parse_session_result(&value),
        Ok(Err(rpc)) => return Err(rpc.to_string()),
        Err(err) => return Err(err.to_string()),
    };
    Ok((init, parsed, lost))
}
