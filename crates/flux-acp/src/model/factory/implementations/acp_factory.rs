use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::config::{AgentSettings, SettingField};
use flux_agent::factory::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus, SessionStartOptions,
    TerminalCommand,
};
use flux_agent::region::RouteKey;
use flux_agent::session::{SavedSession, Session};
use flux_agent::types::{
    AgentDescriptor, Capabilities, EffortOption, ModeOption, RateLimits, UserInput,
};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;

use crate::cli::{Cli, proxy_env_pairs};
use crate::mcp_bridge::McpBridgeServer;
use crate::model::factory::{
    AcpConnection, AcpFactory, AcpProfile, ConnectionState, handle_agent_request, run_handshake,
};
use crate::process::{AcpProcess, ProcessEvent, SpawnOptions, lock, recv_with_timeout, safe_cwd};
use crate::protocol::{
    filter_sessions_for_cwd, group_models_from_ids, initialize_params, parse_initialize,
    parse_session_list, parse_session_result, prompt_params, session_cancel_params,
    session_close_params, session_list_params, session_load_params, session_new_params,
    set_config_option_params,
};
use crate::translate::AcpTranslator;
use crate::usage::fetch_agy_usage;

pub(in crate::model::factory) const INIT_TIMEOUT: Duration = Duration::from_secs(20);

pub(in crate::model::factory) const RPC_TIMEOUT: Duration = Duration::from_secs(30);

pub(in crate::model::factory) const LOAD_TIMEOUT: Duration = Duration::from_secs(30);

const ASK_TIMEOUT: Duration = Duration::from_secs(60);

/// Fast models preferred for one-shot utility prompts (e.g. commit message generation).
const GEMINI_FAST_MODELS: [&str; 4] = [
    "gemini-4-hydrogen-low",
    "gemini-3.8-flash-low",
    "gemini-4-hydrogen-medium",
    "gemini-4-argon-low",
];

impl AcpFactory {
    pub fn new(profile: AcpProfile) -> Self {
        Self { profile }
    }

    /// Factory for Google Gemini (`agy acp`).
    pub fn gemini() -> Self {
        Self::new(AcpProfile::gemini())
    }

    /// Overrides the stdio MCP bridge command (used by integration tests where `current_exe()` is
    /// the test harness binary rather than `flux`).
    pub fn with_mcp_bridge(mut self, program: impl Into<String>, prefix_args: Vec<String>) -> Self {
        self.profile.mcp_bridge_override = Some((program.into(), prefix_args));
        self
    }

    fn locate_cli(&self, settings: &AgentSettings) -> Option<Cli> {
        let names: Vec<&str> = self
            .profile
            .binary_names
            .iter()
            .map(String::as_str)
            .collect();
        Cli::locate(
            settings.executable.as_deref(),
            self.profile.path_env.as_deref(),
            &names,
        )
    }

    fn acp_args_for(&self, settings: &AgentSettings, strip_user_extra_args: bool) -> Vec<String> {
        let mut args = self.profile.acp_args.clone();
        if self.profile.antigravity_cli {
            if settings.custom_bool("sandbox", false) {
                args.push("--sandbox".into());
            }
            if settings.custom_bool("disable_telemetry", false) {
                args.push("--disable-telemetry".into());
            }
            if !strip_user_extra_args && settings.custom_bool("skip_permissions", false) {
                args.push("--dangerously-skip-permissions".into());
            }
        }
        if !strip_user_extra_args {
            args.extend(settings.extra_args.iter().cloned());
        }
        args
    }

    fn bridge_command(&self) -> Option<(String, Vec<String>)> {
        if let Some(custom) = &self.profile.mcp_bridge_override {
            return Some(custom.clone());
        }
        std::env::current_exe()
            .ok()
            .map(|exe| (exe.to_string_lossy().into_owned(), Vec::new()))
    }
}

impl AgentFactory for AcpFactory {
    fn descriptor(&self) -> &AgentDescriptor {
        &self.profile.descriptor
    }

    fn capabilities(&self) -> &Capabilities {
        &self.profile.capabilities
    }

    fn settings_schema(&self) -> &[SettingField] {
        &self.profile.settings_schema
    }

    fn default_modes(&self) -> Vec<ModeOption> {
        self.profile.default_modes.clone()
    }

    fn default_efforts(&self) -> Vec<EffortOption> {
        self.profile.default_efforts.clone()
    }

    fn probe(&self, settings: &AgentSettings) -> AgentStatus {
        let Some(cli) = self.locate_cli(settings) else {
            return AgentStatus::Missing;
        };
        let version = match cli.version(&settings.proxy) {
            Ok(v) => v,
            Err(err) => return AgentStatus::Failed(err),
        };

        // Spawn a short-lived ACP server and call `initialize` + `session/list` (`{}`):
        // checks authentication WITHOUT creating an empty saved conversation (`PROTOCOL.md` §0.3).
        let cwd = flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"));
        let spawn = SpawnOptions {
            program: cli.path.clone(),
            args: self.profile.acp_args.clone(),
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

        let auth_check =
            process.request_sync("session/list", session_list_params(None), RPC_TIMEOUT);
        process.close();

        match auth_check {
            Ok(Err(rpc)) if rpc.is_auth_required() => AgentStatus::SignedOut {
                executable: cli.path,
                version: init.agent_version.or(Some(version)),
                auth_methods: init.auth_methods,
            },
            Ok(Ok(_)) => {
                let models = if self.profile.antigravity_cli {
                    cli.list_models(&settings.proxy)
                        .map(|raw| group_models_from_ids(&raw, &self.profile.default_efforts))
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
                    modes: self.profile.default_modes.clone(),
                    efforts: self.profile.default_efforts.clone(),
                }
            }
            Ok(Err(rpc)) => AgentStatus::Failed(rpc.to_string()),
            Err(err) => AgentStatus::Failed(err.to_string()),
        }
    }

    fn effective_route(&self, settings: &AgentSettings) -> RouteKey {
        RouteKey::resolve(&settings.proxy, flux_agent::region::system_proxy())
    }

    fn login_command(&self, settings: &AgentSettings) -> Option<TerminalCommand> {
        let cli = self.locate_cli(settings)?;
        if self.profile.login_args.is_empty() {
            return None;
        }
        Some(TerminalCommand {
            program: cli.path,
            args: self.profile.login_args.clone(),
            env: proxy_env_pairs(&settings.proxy),
        })
    }

    fn terminal_resume_command(
        &self,
        settings: &AgentSettings,
        _cwd: &Path,
        session_id: Option<&str>,
    ) -> Option<TerminalCommand> {
        if !self.profile.antigravity_cli {
            return None;
        }
        let cli = self.locate_cli(settings)?;
        let args = match session_id {
            Some(id) => vec!["--conversation".into(), id.to_string()],
            None => Vec::new(),
        };
        Some(TerminalCommand {
            program: cli.path,
            args,
            env: proxy_env_pairs(&settings.proxy),
        })
    }

    fn start_session(
        &self,
        options: SessionStartOptions,
    ) -> Result<
        (
            Box<dyn AgentConnection>,
            async_mpsc::UnboundedReceiver<AgentEvent>,
        ),
        AgentError,
    > {
        // `agy acp` saves every conversation and has no switch to keep one off the disk.
        if options.ephemeral {
            return Err(AgentError::Other(
                "This agent saves its conversations to disk and can't run a private step.".into(),
            ));
        }
        let cli = self
            .locate_cli(&options.settings)
            .ok_or(AgentError::NotInstalled)?;
        let mut args = self.acp_args_for(&options.settings, options.strip_user_extra_args);
        let desired_mode_ref = options.mode.as_deref().or(options.settings.mode.as_deref());
        // The Bypass mode is Flux's own: the translator approves the requests, so switching to
        // another mode asks again. Only the agent's "Skip permission prompts" setting makes the
        // process skip them (`--dangerously-skip-permissions`, `acp_args_for`) — for the whole run.
        // Automated flow sessions strip user bypass flags completely.
        let skips_permissions = !options.strip_user_extra_args
            && self.profile.antigravity_cli
            && options.settings.custom_bool("skip_permissions", false);
        let start_bypass = !options.strip_user_extra_args
            && desired_mode_ref.map(crate::protocol::mode_role_from_id)
                == Some(flux_agent::ModeRole::BypassPermissions)
            || skips_permissions;
        if self.profile.antigravity_cli {
            for dir in &options.additional_dirs {
                args.push("--add-dir".into());
                args.push(dir.to_string_lossy().into_owned());
            }
        }

        let (events_tx, events_rx) = async_mpsc::unbounded();

        let auto_approve_flux: HashSet<String> = options
            .mcp_tools
            .iter()
            .filter(|spec| spec.read_only || spec.self_confirm)
            .map(|spec| spec.name.clone())
            .collect();

        let (bridge, mcp_servers) = if !options.mcp_tools.is_empty() {
            if let Some((prog, prefix)) = self.bridge_command() {
                let server = McpBridgeServer::start(options.mcp_tools.clone(), events_tx.clone())?;
                let entry = server.server_entry(&prog, &prefix);
                (Some(Arc::new(server)), vec![entry])
            } else {
                (None, Vec::new())
            }
        } else {
            (None, Vec::new())
        };

        let spawn = SpawnOptions {
            program: cli.path.clone(),
            args,
            cwd: safe_cwd(&options.cwd),
            proxy: options.settings.proxy.clone(),
            extra_env: options.extra_env.clone(),
        };
        let (process, proc_events) = AcpProcess::spawn(&spawn)?;

        let mut translator = AcpTranslator::new(auto_approve_flux);
        translator.set_bypass_permissions(start_bypass);
        let state = Arc::new(Mutex::new(ConnectionState {
            session_id: None,
            init_failed: false,
            next_msg_id: 1,
            queued: Vec::new(),
            translator,
            last_limits_fetch: None,
        }));

        let conn = AcpConnection {
            agent_id: self.profile.descriptor.id.clone(),
            cli_path: cli.path.clone(),
            proxy: options.settings.proxy.clone(),
            antigravity_cli: self.profile.antigravity_cli,
            skips_permissions,
            process: process.clone(),
            state: state.clone(),
            bridge: bridge.clone(),
            events_tx: events_tx.clone(),
        };

        // Background handshake (`initialize` -> `session/new` or `session/resume` -> initial config
        // -> flush queued commands -> initial limits fetch). Runs off the UI thread!
        {
            let process = process.clone();
            let state = state.clone();
            let events_tx = events_tx.clone();
            let cli_path = cli.path.clone();
            let proxy = options.settings.proxy.clone();
            let antigravity_cli = self.profile.antigravity_cli;
            let cwd = options.cwd.clone();
            let resume_id = options
                .resume
                .then_some(options.session_id.clone())
                .flatten();
            let additional_dirs = options.additional_dirs.clone();
            let desired_model = options.model.or(options.settings.model);
            let desired_effort = options.effort.or(options.settings.effort);
            let desired_mode = options.mode.or(options.settings.mode);
            let system_prompt_append = options.system_prompt_append.clone();

            thread::Builder::new()
                .name("acp-init".into())
                .spawn(move || {
                    run_handshake(
                        &process,
                        &state,
                        &events_tx,
                        &cli_path,
                        &proxy,
                        antigravity_cli,
                        &cwd,
                        resume_id.as_deref(),
                        &mcp_servers,
                        &additional_dirs,
                        desired_model.as_deref(),
                        desired_effort.as_deref(),
                        desired_mode.as_deref(),
                        system_prompt_append.as_deref(),
                    );
                })
                .map_err(AgentError::Io)?;
        }

        // Pump `ProcessEvent`s into `AgentEvent`s.
        {
            let process = process.clone();
            let state = state.clone();
            let events_tx = events_tx.clone();
            let bridge = bridge.clone();
            thread::Builder::new()
                .name("acp-events".into())
                .spawn(move || {
                    let mut proc_events = proc_events;
                    while let Some(event) = block_on(proc_events.next()) {
                        match event {
                            ProcessEvent::Notification { method, params } => {
                                if method == "session/update" {
                                    let mapped = lock(&state).translator.translate_update(&params);
                                    for ev in mapped {
                                        let _ = events_tx.unbounded_send(ev);
                                    }
                                }
                            }
                            ProcessEvent::Request { id, method, params } => {
                                handle_agent_request(
                                    &process, &state, &events_tx, id, &method, &params,
                                );
                            }
                            ProcessEvent::Exited { code, stderr } => {
                                if let Some(ref b) = bridge {
                                    b.stop();
                                }
                                let _ =
                                    events_tx.unbounded_send(AgentEvent::Exited { code, stderr });
                                break;
                            }
                            ProcessEvent::Barrier(done) => {
                                let _ = done.send(());
                            }
                        }
                    }
                })
                .map_err(AgentError::Io)?;
        }

        Ok((Box::new(conn), events_rx))
    }

    fn list_sessions(
        &self,
        settings: &AgentSettings,
        cwd: &Path,
    ) -> Result<Vec<SavedSession>, AgentError> {
        let cli = self.locate_cli(settings).ok_or(AgentError::NotInstalled)?;
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.profile.acp_args.clone(),
            cwd: safe_cwd(cwd),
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
            Ok(filter_sessions_for_cwd(
                listed,
                cwd,
                self.profile.descriptor.id.as_str(),
            ))
        })();
        process.close();
        res
    }

    fn load_session(
        &self,
        settings: &AgentSettings,
        cwd: &Path,
        session_id: &str,
    ) -> Result<Session, AgentError> {
        let cli = self.locate_cli(settings).ok_or(AgentError::NotInstalled)?;
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.profile.acp_args.clone(),
            cwd: safe_cwd(cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, mut proc_events) = AcpProcess::spawn(&spawn)?;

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

        let mut session = Session::new(self.profile.descriptor.id.clone(), cwd.to_path_buf());
        let mut translator = AcpTranslator::default();

        let load_res = match recv_with_timeout(load_rx, LOAD_TIMEOUT) {
            Some(Ok(Ok(val))) => Ok(val),
            Some(Ok(Err(rpc))) => Err(if rpc.is_auth_required() {
                AgentError::AuthRequired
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

    fn delete_session(
        &self,
        settings: &AgentSettings,
        _cwd: &Path,
        session_id: &str,
    ) -> Result<(), AgentError> {
        if !self.profile.antigravity_cli {
            return Err(AgentError::Unsupported("delete_session"));
        }
        let cli = self.locate_cli(settings).ok_or(AgentError::NotInstalled)?;
        cli.delete_conversation(session_id, &settings.proxy)
    }

    fn ask(
        &self,
        settings: &AgentSettings,
        cwd: &Path,
        prompt: &str,
        model: Option<&str>,
        stop: &AtomicBool,
    ) -> Result<String, AgentError> {
        if stop.load(Ordering::Relaxed) {
            return Err(AgentError::Stopped);
        }
        let cli = self.locate_cli(settings).ok_or(AgentError::NotInstalled)?;
        let spawn = SpawnOptions {
            program: cli.path.clone(),
            args: self.profile.acp_args.clone(),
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

            let input = UserInput {
                text: prompt.to_string(),
                images: Vec::new(),
                priority: None,
            };
            let (_, mut prompt_rx) =
                process.request("session/prompt", prompt_params(&session_id, &input))?;

            let mut text = String::new();
            let deadline = Instant::now() + ASK_TIMEOUT;
            loop {
                while let Ok(ev) = proc_events.try_recv() {
                    match ev {
                        ProcessEvent::Notification { method, params }
                            if method == "session/update" =>
                        {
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
                                let _ = process
                                    .respond(&id, crate::protocol::permission_cancelled_response());
                            } else if method == "elicitation/create" {
                                let _ = process
                                    .respond(&id, crate::protocol::elicitation_decline_response());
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
                    let _ = process.notify("session/cancel", session_cancel_params(&session_id));
                    return Err(AgentError::Stopped);
                }
                match prompt_rx.try_recv() {
                    Ok(Some(Ok(_))) => {
                        // Drain any final chunks that arrived right alongside the result.
                        while let Ok(ProcessEvent::Notification { method, params }) =
                            proc_events.try_recv()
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
                            let _ = process
                                .notify("session/cancel", session_cancel_params(&session_id));
                            return Err(AgentError::Timeout("ask timed out".into()));
                        }
                        thread::sleep(Duration::from_millis(20));
                    }
                }
            }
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
        if self.profile.antigravity_cli
            && let Some(ref sid) = created_session_id
        {
            let _ = cli.delete_conversation(sid, &settings.proxy);
        }

        outcome
    }

    fn fetch_limits(&self, settings: &AgentSettings) -> Result<Option<RateLimits>, AgentError> {
        if !self.profile.antigravity_cli {
            return Ok(None);
        }
        let cli = self.locate_cli(settings).ok_or(AgentError::NotInstalled)?;
        // Never invoke `agy -p /usage` when unauthenticated (`PROTOCOL.md` §0.12 — it hangs!).
        match self.probe_auth_only(&cli, settings) {
            Ok(true) => {}
            Ok(false) => return Err(AgentError::AuthRequired),
            Err(err) => return Err(err),
        }
        fetch_agy_usage(&cli.path, &settings.proxy).map_err(AgentError::Other)
    }
}

impl AcpFactory {
    fn probe_auth_only(&self, cli: &Cli, settings: &AgentSettings) -> Result<bool, AgentError> {
        let cwd = flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"));
        let spawn = SpawnOptions {
            program: cli.path.clone(),
            args: self.profile.acp_args.clone(),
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
}
