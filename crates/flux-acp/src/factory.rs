//! Generic ACP v1 [`flux_agent::AgentFactory`] + [`flux_agent::AgentConnection`] and the built-in
//! Google Gemini (`agy acp`) profile.

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::config::{AgentSettings, SettingField, SettingKind};
use flux_agent::factory::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus, SessionStartOptions,
    TerminalCommand,
};
use flux_agent::mcp::ToolOutput;
use flux_agent::region::RouteKey;
use flux_agent::session::{Answer, SavedSession, Session};
use flux_agent::types::{
    AgentDescriptor, AgentIcon, AgentId, Capabilities, EffortOption, InstallOption,
    MessageLifecycle, ModeOption, RateLimits, UserInput,
};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;
use serde_json::{Value, json};

use crate::cli::{AGY_PATH_ENV, Cli, proxy_env_pairs};
use crate::mcp_bridge::McpBridgeServer;
use crate::process::{AcpProcess, ProcessEvent, SpawnOptions, lock, recv_with_timeout, safe_cwd};
use crate::protocol::{
    McpServerEntry, filter_sessions_for_cwd, gemini_default_efforts, gemini_default_modes,
    group_models_from_ids, initialize_params, parse_initialize, parse_prompt_result,
    parse_session_list, parse_session_result, prompt_params, session_cancel_params,
    session_close_params, session_list_params, session_load_params, session_new_params,
    session_resume_params, set_config_option_params,
};
use crate::translate::{AcpTranslator, RequestAction};
use crate::usage::fetch_agy_usage;

/// Stable agent identifier for Google Gemini via Antigravity CLI (`agy acp`).
pub const GEMINI_AGENT_ID: &str = "gemini";

const INIT_TIMEOUT: Duration = Duration::from_secs(20);
const RPC_TIMEOUT: Duration = Duration::from_secs(30);
/// How long a finished prompt waits for the event loop to take in the text sent before its answer.
const PROMPT_BARRIER_WAIT: Duration = Duration::from_secs(2);
const LOAD_TIMEOUT: Duration = Duration::from_secs(30);
const ASK_TIMEOUT: Duration = Duration::from_secs(60);
/// Minimum interval between automatic `agy -p /usage` refreshes inside a live session.
const LIMITS_COOLDOWN: Duration = Duration::from_secs(60);

/// Fast models preferred for one-shot utility prompts (e.g. commit message generation).
const GEMINI_FAST_MODELS: [&str; 4] = [
    "gemini-4-hydrogen-low",
    "gemini-3.8-flash-low",
    "gemini-4-hydrogen-medium",
    "gemini-4-argon-low",
];

/// Configuration describing one ACP-speaking CLI agent.
///
/// Adding another ACP agent (e.g. Qwen Code, Codex-ACP) only requires constructing a new
/// [`AcpProfile`] and registering `AcpFactory::new(profile)` in `AgentRegistry`.
#[derive(Debug, Clone)]
pub struct AcpProfile {
    pub descriptor: AgentDescriptor,
    pub capabilities: Capabilities,
    pub settings_schema: Vec<SettingField>,
    /// Executable basenames searched on `PATH` and standard install folders.
    pub binary_names: Vec<String>,
    /// Environment variable overriding the executable path (e.g. `FLUX_AGY_PATH`).
    pub path_env: Option<String>,
    /// Base arguments to start the ACP server (e.g. `["acp"]` for `agy acp`).
    pub acp_args: Vec<String>,
    /// Arguments for interactive login in Flux's terminal (e.g. `["--login"]`).
    pub login_args: Vec<String>,
    /// Default modes known before the first handshake.
    pub default_modes: Vec<ModeOption>,
    /// Default thinking/effort levels known before the first handshake.
    pub default_efforts: Vec<EffortOption>,
    /// Whether this agent supports Antigravity CLI extensions (`agy models`, `agy -p /usage`,
    /// `agy conversations clean --yes <id>`, `agy --conversation <id>`).
    pub antigravity_cli: bool,
    /// Optional explicit MCP bridge command override `(program, prefix_args)` used by tests;
    /// `None` uses `std::env::current_exe()` (`flux --mcp-bridge <endpoint>`).
    pub mcp_bridge_override: Option<(String, Vec<String>)>,
}

impl AcpProfile {
    /// Built-in profile for Google Gemini via Antigravity CLI (`agy acp`).
    pub fn gemini() -> Self {
        #[cfg(not(windows))]
        let binary_names = vec!["agy".into()];
        #[cfg(windows)]
        let binary_names = vec!["agy.exe".into(), "agy.cmd".into(), "agy".into()];

        #[cfg(not(windows))]
        let install_commands = vec![InstallOption {
            label: "Native installer".into(),
            command: "curl -fsSL https://antigravity.google/install.sh | bash".into(),
        }];
        #[cfg(windows)]
        let install_commands = vec![InstallOption {
            label: "Native installer".into(),
            command: "irm https://antigravity.google/install.ps1 | iex".into(),
        }];

        Self {
            descriptor: AgentDescriptor {
                id: AgentId::from(GEMINI_AGENT_ID),
                name: "Gemini".into(),
                full_name: "Google Gemini".into(),
                cli_label: "Antigravity CLI".into(),
                icon: AgentIcon::Gemini,
                brand_color: 0x4E8CF7,
                process_names: vec!["agy".into()],
                default_blocked_countries: vec!["RU".into()],
                install_commands,
                docs_url: Some("https://antigravity.google/docs/cli/acp/".into()),
            },
            capabilities: Capabilities {
                rate_limits: true,
                context_usage: true,
                edit_diff_before_accept: false,
                edit_and_resend: false,
                file_rollback: true,
                live_subagents: false,
                shell_context_without_turn: false,
                post_edit_diagnostics_hook: false,
                questions: true,
                plan_approval: false,
                tasks: true,
                background_tasks: false,
                images: true,
                history: true,
                delete_session: true,
                rename_session: false,
                open_in_terminal: true,
                one_shot_ask: true,
                mcp_tools: true,
                mid_turn_steer: true,
            },
            settings_schema: vec![
                SettingField {
                    key: "sandbox".into(),
                    label: "Run commands in terminal sandbox".into(),
                    description: Some("Passes --sandbox to agy acp.".into()),
                    kind: SettingKind::Bool { default: false },
                },
                SettingField {
                    key: "disable_telemetry".into(),
                    label: "Disable telemetry".into(),
                    description: Some("Passes --disable-telemetry to agy acp.".into()),
                    kind: SettingKind::Bool { default: false },
                },
                SettingField {
                    key: "skip_permissions".into(),
                    label: "Skip permission prompts".into(),
                    description: Some("Passes --dangerously-skip-permissions to agy acp.".into()),
                    kind: SettingKind::Bool { default: false },
                },
            ],
            binary_names,
            path_env: Some(AGY_PATH_ENV.into()),
            acp_args: vec!["acp".into()],
            login_args: vec!["--login".into()],
            default_modes: gemini_default_modes(),
            default_efforts: gemini_default_efforts(),
            antigravity_cli: true,
            mcp_bridge_override: None,
        }
    }
}

/// [`AgentFactory`] implementation backed by any ACP v1 CLI agent.
pub struct AcpFactory {
    profile: AcpProfile,
}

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

// --- Live session connection ---

enum QueuedCommand {
    Send { uuid: String, input: UserInput },
    SetMode(String),
    SetModel(String),
    SetEffort(String),
}

struct ConnectionState {
    session_id: Option<String>,
    init_failed: bool,
    next_msg_id: u64,
    queued: Vec<QueuedCommand>,
    translator: AcpTranslator,
    last_limits_fetch: Option<Instant>,
}

struct AcpConnection {
    agent_id: AgentId,
    cli_path: PathBuf,
    proxy: flux_agent::ProxyConfig,
    antigravity_cli: bool,
    /// The process runs with `--dangerously-skip-permissions` (the agent's setting): it asks
    /// nothing whatever the mode, so the session stays in Bypass.
    skips_permissions: bool,
    process: Arc<AcpProcess>,
    state: Arc<Mutex<ConnectionState>>,
    bridge: Option<Arc<McpBridgeServer>>,
    events_tx: async_mpsc::UnboundedSender<AgentEvent>,
}

impl AgentConnection for AcpConnection {
    fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    fn pid(&self) -> Option<u32> {
        Some(self.process.pid())
    }

    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError> {
        let (session_id, uuid) = {
            let mut guard = lock(&self.state);
            if guard.init_failed {
                return Err(AgentError::Protocol(
                    "ACP session failed to initialize".into(),
                ));
            }
            let uuid = format!("acp-msg-{}", guard.next_msg_id);
            guard.next_msg_id += 1;
            match guard.session_id.clone() {
                Some(id) => (id, uuid),
                None => {
                    guard.queued.push(QueuedCommand::Send {
                        uuid: uuid.clone(),
                        input,
                    });
                    return Ok(Some(uuid));
                }
            }
        };
        dispatch_prompt(
            &self.process,
            &self.state,
            &self.events_tx,
            &self.cli_path,
            &self.proxy,
            self.antigravity_cli,
            &session_id,
            uuid.clone(),
            input,
        )?;
        Ok(Some(uuid))
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let session_id = {
            let mut guard = lock(&self.state);
            let mut remaining = Vec::with_capacity(guard.queued.len());
            for cmd in guard.queued.drain(..) {
                match cmd {
                    QueuedCommand::Send { uuid, .. } => {
                        let _ = self.events_tx.unbounded_send(AgentEvent::UserLifecycle {
                            uuid,
                            state: MessageLifecycle::Cancelled,
                        });
                    }
                    other => remaining.push(other),
                }
            }
            guard.queued = remaining;
            for ev in guard.translator.clear_pending_on_cancel() {
                let _ = self.events_tx.unbounded_send(ev);
            }
            guard.session_id.clone()
        };
        if let Some(session_id) = session_id {
            self.process
                .notify("session/cancel", session_cancel_params(&session_id))?;
        }
        Ok(())
    }

    fn cancel_queued(&self, uuid: &str) -> Result<(), AgentError> {
        let mut guard = lock(&self.state);
        let before = guard.queued.len();
        guard.queued.retain(
            |cmd| !matches!(cmd, QueuedCommand::Send { uuid: queued_id, .. } if queued_id == uuid),
        );
        if guard.queued.len() < before {
            let _ = self.events_tx.unbounded_send(AgentEvent::UserLifecycle {
                uuid: uuid.to_string(),
                state: MessageLifecycle::Cancelled,
            });
        }
        Ok(())
    }

    fn answer(&self, request_id: &str, answer: Answer) -> Result<(), AgentError> {
        let encoded = lock(&self.state)
            .translator
            .encode_answer(request_id, &answer);
        if let Some((rpc_id, result)) = encoded {
            self.process.respond(&rpc_id, result)?;
        }
        Ok(())
    }

    fn answer_tool(&self, request_id: &str, output: ToolOutput) -> Result<(), AgentError> {
        match &self.bridge {
            Some(bridge) => bridge.answer_tool(request_id, output),
            None => Err(AgentError::Unsupported("mcp_tools")),
        }
    }

    fn set_mode(&self, mode_id: &str) -> Result<(), AgentError> {
        // A process that skips permissions can't be made to ask: the session stays in Bypass
        // rather than show a mode that asks while nothing is asked.
        let is_bypass = self.skips_permissions
            || crate::protocol::mode_role_from_id(mode_id)
                == flux_agent::ModeRole::BypassPermissions;
        let session_id = {
            let mut guard = lock(&self.state);
            guard.translator.set_bypass_permissions(is_bypass);
            if is_bypass {
                let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
                    models: None,
                    modes: None,
                    efforts: None,
                    current_model: None,
                    current_mode: Some(crate::protocol::BYPASS_PERMISSIONS_MODE_ID.into()),
                    current_effort: None,
                });
                return Ok(());
            }
            match guard.session_id.clone() {
                Some(id) => id,
                None => {
                    guard
                        .queued
                        .push(QueuedCommand::SetMode(mode_id.to_string()));
                    return Ok(());
                }
            }
        };
        dispatch_config_option(
            &self.process,
            &self.state,
            &self.events_tx,
            &session_id,
            "mode",
            mode_id,
        )
    }

    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError> {
        let Some(model_id) = model_id else {
            return Ok(());
        };
        let session_id = {
            let mut guard = lock(&self.state);
            match guard.session_id.clone() {
                Some(id) => id,
                None => {
                    guard
                        .queued
                        .push(QueuedCommand::SetModel(model_id.to_string()));
                    return Ok(());
                }
            }
        };
        dispatch_config_option(
            &self.process,
            &self.state,
            &self.events_tx,
            &session_id,
            "model",
            model_id,
        )
    }

    fn set_effort(&self, effort_id: Option<&str>) -> Result<(), AgentError> {
        let Some(effort_id) = effort_id else {
            return Ok(());
        };
        let session_id = {
            let mut guard = lock(&self.state);
            match guard.session_id.clone() {
                Some(id) => id,
                None => {
                    guard
                        .queued
                        .push(QueuedCommand::SetEffort(effort_id.to_string()));
                    return Ok(());
                }
            }
        };
        dispatch_config_option(
            &self.process,
            &self.state,
            &self.events_tx,
            &session_id,
            "thought_level",
            effort_id,
        )
    }

    fn fetch_limits(&self) -> Result<(), AgentError> {
        if !self.antigravity_cli {
            return Err(AgentError::Unsupported("rate_limits"));
        }
        spawn_limits_fetch(
            self.cli_path.clone(),
            self.proxy.clone(),
            self.state.clone(),
            self.events_tx.clone(),
            true,
        );
        Ok(())
    }

    fn close(&self) {
        if let Some(session_id) = lock(&self.state).session_id.clone() {
            let _ = self.process.request_sync(
                "session/close",
                session_close_params(&session_id),
                Duration::from_secs(2),
            );
        }
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.close();
    }

    fn kill(&self) {
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.kill();
    }
}

#[allow(clippy::too_many_arguments)]
fn run_handshake(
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

#[allow(clippy::too_many_arguments)]
fn dispatch_prompt(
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

fn dispatch_config_option(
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

fn handle_agent_request(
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

fn spawn_limits_fetch(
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
