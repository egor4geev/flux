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
use flux_agent::types::{AgentDescriptor, Capabilities, EffortOption, ModeOption, RateLimits};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;

use crate::cli::{Cli, proxy_env_pairs};
use crate::mcp_bridge::McpBridgeServer;
use crate::model::factory::{
    AcpConnection, AcpFactory, AcpProfile, ConnectionState, handle_agent_request, run_handshake,
};
use crate::process::{AcpProcess, ProcessEvent, SpawnOptions, lock, safe_cwd};
use crate::services::factory;
use crate::translate::AcpTranslator;
use crate::usage::fetch_agy_usage;

/// How long a verified auth probe stays valid for [`AcpFactory::fetch_limits`].
const AUTH_CACHE_TTL: Duration = Duration::from_secs(300);

impl AcpFactory {
    pub fn new(profile: AcpProfile) -> Self {
        Self {
            profile,
            auth_cache: Arc::new(Mutex::new(None)),
        }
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
        factory::current_bridge_command()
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

    fn tool_call_limit(&self) -> Option<Duration> {
        self.profile.tool_call_limit
    }

    fn probe(&self, settings: &AgentSettings) -> AgentStatus {
        let Some(cli) = self.locate_cli(settings) else {
            self.clear_auth_cache();
            return AgentStatus::Missing;
        };
        let status = factory::probe_agent(cli, settings, &self.profile);
        match &status {
            AgentStatus::Ready { executable, .. } => {
                self.record_auth(executable.clone(), settings.proxy.clone());
            }
            _ => self.clear_auth_cache(),
        }
        status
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
        let state = connection_state(translator, options.may_be_unsaved);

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
        factory::list_sessions(&spawn, cwd, self.profile.descriptor.id.as_str())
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
        factory::load_session(&spawn, cwd, session_id, &self.profile.descriptor.id)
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
        factory::ask(&cli, settings, &self.profile, cwd, prompt, model, stop)
    }

    fn fetch_limits(&self, settings: &AgentSettings) -> Result<Option<RateLimits>, AgentError> {
        if !self.profile.antigravity_cli {
            return Ok(None);
        }
        let cli = self.locate_cli(settings).ok_or(AgentError::NotInstalled)?;
        // Never invoke `agy -p /usage` when unauthenticated (`PROTOCOL.md` §0.12 — it hangs!).
        // Reuse a recent successful probe/auth check for the same binary and proxy to skip the
        // extra `agy acp` `initialize` + `session/list` round-trip.
        if !self.has_cached_auth(&cli.path, &settings.proxy) {
            match self.probe_auth_only(&cli, settings) {
                Ok(true) => self.record_auth(cli.path.clone(), settings.proxy.clone()),
                Ok(false) => {
                    self.clear_auth_cache();
                    return Err(AgentError::AuthRequired);
                }
                Err(err) => {
                    self.clear_auth_cache();
                    return Err(err);
                }
            }
        }
        match fetch_agy_usage(&cli.path, &settings.proxy) {
            Ok(limits) => Ok(limits),
            Err(err) => {
                self.clear_auth_cache();
                Err(AgentError::Other(err))
            }
        }
    }
}

impl AcpFactory {
    fn probe_auth_only(&self, cli: &Cli, settings: &AgentSettings) -> Result<bool, AgentError> {
        factory::probe_auth_only(cli, settings, &self.profile)
    }

    fn has_cached_auth(&self, cli_path: &Path, proxy: &flux_agent::ProxyConfig) -> bool {
        lock(&self.auth_cache)
            .as_ref()
            .is_some_and(|(cached_path, cached_proxy, at)| {
                cached_path == cli_path && cached_proxy == proxy && at.elapsed() < AUTH_CACHE_TTL
            })
    }

    fn record_auth(&self, cli_path: PathBuf, proxy: flux_agent::ProxyConfig) {
        *lock(&self.auth_cache) = Some((cli_path, proxy, Instant::now()));
    }

    fn clear_auth_cache(&self) {
        *lock(&self.auth_cache) = None;
    }
}

fn connection_state(
    translator: crate::translate::AcpTranslator,
    may_be_unsaved: bool,
) -> Arc<Mutex<ConnectionState>> {
    Arc::new(Mutex::new(ConnectionState {
        session_id: None,
        init_failed: false,
        next_msg_id: 1,
        queued: Vec::new(),
        may_be_unsaved,
        writing_prompt: false,
        cancel_after_write: false,
        translator,
        last_limits_fetch: None,
    }))
}
