use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::config::{AgentSettings, SettingField, SettingKind};
use flux_agent::factory::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus, SessionStartOptions,
    TerminalCommand,
};
use flux_agent::mcp::McpServer;
use flux_agent::region::RouteKey;
use flux_agent::session::{SavedSession, Session};
use flux_agent::types::{
    AgentDescriptor, AgentIcon, AgentId, Capabilities, EffortOption, InstallOption, ModeOption,
    RateLimits, SessionCatalog,
};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;
use serde_json::json;

use crate::cli::{ASK_STOPPED, Cli, LaunchOptions};
use crate::model::factory::{
    ClaudeConnection, ClaudeFactory, ConnectionState, USAGE_RETRY_BACKOFF, fetch_initial_usage,
    handle_cli_request, lock, note_limits_event, proxy_env, recv_with_deadline,
    spawn_post_turn_usage_fetch, system_prompt_file,
};
use crate::process::{Process, ProcessEvent};
use crate::protocol::{self, HostRequest, Incoming};
use crate::translate::initialize_request;
use crate::types::{Effort, PermissionMode, claude_efforts, claude_modes, rate_limits_from_usage};

/// Stable agent identifier for Claude Code.
pub const AGENT_ID: &str = "claude";

/// Total timeout for standalone [`ClaudeFactory::fetch_limits`].
const PROBE_LIMITS_TIMEOUT: Duration = Duration::from_secs(20);

/// How long [`ClaudeFactory::session_catalog`] waits for the answer to `initialize` (0.2 s on a
/// fast machine).
const CATALOG_TIMEOUT: Duration = Duration::from_secs(10);

impl Default for ClaudeFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl ClaudeFactory {
    pub fn new() -> Self {
        #[cfg(not(windows))]
        let install_commands = vec![
            InstallOption {
                label: "Native installer".into(),
                command: "curl -fsSL https://claude.ai/install.sh | bash".into(),
            },
            InstallOption {
                label: "Homebrew".into(),
                command: "brew install --cask claude-code".into(),
            },
        ];
        #[cfg(windows)]
        let install_commands = vec![
            InstallOption {
                label: "Native installer".into(),
                command: "irm https://claude.ai/install.ps1 | iex".into(),
            },
            InstallOption {
                label: "npm".into(),
                command: "npm install -g @anthropic-ai/claude-code".into(),
            },
        ];

        Self {
            descriptor: AgentDescriptor {
                id: AgentId::from(AGENT_ID),
                name: "Claude".into(),
                full_name: "Claude Code".into(),
                cli_label: "Claude Code CLI".into(),
                icon: AgentIcon::Claude,
                brand_color: 0xD97757,
                process_names: vec!["claude".into()],
                default_blocked_countries: vec!["RU".into()],
                install_commands,
                docs_url: Some("https://docs.anthropic.com/en/docs/claude-code".into()),
            },
            capabilities: Capabilities {
                rate_limits: true,
                context_usage: true,
                edit_diff_before_accept: true,
                edit_and_resend: true,
                file_rollback: true,
                live_subagents: true,
                shell_context_without_turn: true,
                post_edit_diagnostics_hook: true,
                questions: true,
                plan_approval: true,
                tasks: true,
                background_tasks: true,
                images: true,
                history: true,
                delete_session: true,
                rename_session: true,
                open_in_terminal: true,
                one_shot_ask: true,
                mcp_tools: true,
                mid_turn_steer: true,
                reads_with_shell: false,
            },
            settings_schema: vec![
                SettingField {
                    key: "show_limits".into(),
                    label: "Show subscription limits in status bar".into(),
                    description: None,
                    kind: SettingKind::Bool { default: true },
                },
                SettingField {
                    key: "report_problems".into(),
                    label: "Tell Claude about new problems after edits".into(),
                    description: None,
                    kind: SettingKind::Bool { default: true },
                },
                SettingField {
                    key: "answer_commands".into(),
                    label: "Answer ! shell commands automatically".into(),
                    description: None,
                    kind: SettingKind::Bool { default: true },
                },
            ],
        }
    }
}

impl AgentFactory for ClaudeFactory {
    fn descriptor(&self) -> &AgentDescriptor {
        &self.descriptor
    }

    fn capabilities(&self) -> &Capabilities {
        &self.capabilities
    }

    fn settings_schema(&self) -> &[SettingField] {
        &self.settings_schema
    }

    fn default_modes(&self) -> Vec<ModeOption> {
        claude_modes()
    }

    fn default_efforts(&self) -> Vec<EffortOption> {
        claude_efforts()
    }

    fn new_session_id(&self) -> Option<String> {
        Some(crate::process::new_uuid())
    }

    /// `--no-session-persistence` skips the transcript; Flux's automation sessions also turn
    /// auto-memory off (`CLAUDE_CODE_DISABLE_AUTO_MEMORY`), so nothing of the conversation stays.
    fn supports_ephemeral_sessions(&self) -> bool {
        true
    }

    fn shell_program(&self) -> Option<String> {
        Some(crate::shell::user_shell())
    }

    fn probe(&self, settings: &AgentSettings) -> AgentStatus {
        let Some(cli) = Cli::locate(settings.executable.as_deref()) else {
            return AgentStatus::Missing;
        };
        // The fake CLI used in tests needs no Git Bash on Windows.
        if cfg!(windows)
            && std::env::var_os("FLUX_CLAUDE_PATH").is_none()
            && crate::cli::git_bash().is_none()
        {
            return AgentStatus::NeedsDependency {
                executable: cli.path,
                message: "On Windows, Claude Code runs its commands in Git Bash, which comes with Git for Windows. Install it from git-scm.com, then check again.".into(),
            };
        }
        let version = match cli.version() {
            Ok(version) => version,
            Err(err) => return AgentStatus::Failed(err),
        };
        match cli.auth_status() {
            Ok(status) if status.logged_in => AgentStatus::Ready {
                executable: cli.path,
                version,
                account: status.email,
                tier: None,
                models: Vec::new(),
                modes: claude_modes(),
                efforts: claude_efforts(),
            },
            Ok(_) => AgentStatus::SignedOut {
                executable: cli.path,
                version: Some(version),
                auth_methods: Vec::new(),
            },
            Err(err) => AgentStatus::Failed(err),
        }
    }

    /// `initialize` alone, in a CLI that gets no message: it answers with the models and the
    /// commands and skills of `cwd`, and no conversation is saved (checked with Claude Code
    /// 2.1.292: the answer in 0.21 s, no transcript).
    fn session_catalog(&self, settings: &AgentSettings, cwd: &Path) -> Option<SessionCatalog> {
        let cli = Cli::locate(settings.executable.as_deref())?;
        let options = LaunchOptions {
            cwd: cwd.to_path_buf(),
            extra_args: settings.extra_args.clone(),
            extra_env: proxy_env(&settings.proxy),
            ..LaunchOptions::default()
        };
        let (process, _events) = Process::spawn(&cli, &options).ok()?;
        let answer = process.request(&HostRequest::Initialize(json!({})));
        let answer = recv_with_deadline(answer, Instant::now() + CATALOG_TIMEOUT);
        process.kill();
        let Some(Ok(Ok(response))) = answer else {
            return None;
        };
        Some(SessionCatalog {
            models: protocol::models(&response["models"]),
            commands: protocol::commands(&response["commands"]),
            default_model: None,
        })
    }

    fn effective_route(&self, settings: &AgentSettings) -> RouteKey {
        RouteKey::resolve(&settings.proxy, crate::region::claude_proxy())
    }

    fn login_command(&self, settings: &AgentSettings) -> Option<TerminalCommand> {
        let cli = Cli::locate(settings.executable.as_deref())?;
        let (program, args) = cli.login_command();
        Some(TerminalCommand {
            program,
            args,
            env: crate::cli::terminal_env(),
        })
    }

    fn terminal_resume_command(
        &self,
        settings: &AgentSettings,
        _cwd: &Path,
        session_id: Option<&str>,
    ) -> Option<TerminalCommand> {
        let cli = Cli::locate(settings.executable.as_deref())?;
        let args = match session_id {
            Some(id) => vec!["--resume".into(), id.to_string()],
            None => Vec::new(),
        };
        Some(TerminalCommand {
            program: cli.path,
            args,
            env: crate::cli::terminal_env(),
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
        let cli =
            Cli::locate(options.settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let mut extra_env = proxy_env(&options.settings.proxy);
        extra_env.extend(options.extra_env.iter().cloned());
        let extra_args = if options.strip_user_extra_args {
            Vec::new()
        } else {
            options.settings.extra_args
        };
        let prompt_path = system_prompt_file(options.system_prompt_append.as_deref(), &extra_args)
            .map_err(AgentError::Io)?;
        let append_system_prompt_file = prompt_path.as_ref().map(|path| path.to_path_buf());
        let launch = LaunchOptions {
            cwd: options.cwd.clone(),
            model: options.model.or(options.settings.model),
            permission_mode: options
                .mode
                .or(options.settings.mode)
                .as_deref()
                .and_then(PermissionMode::from_wire),
            effort: options
                .effort
                .or(options.settings.effort)
                .as_deref()
                .and_then(Effort::from_wire),
            resume: options
                .resume
                .then_some(options.session_id.clone())
                .flatten(),
            resume_at: options.resume_at,
            session_id: (!options.resume).then_some(options.session_id).flatten(),
            extra_args,
            extra_env,
            disallow_skip_permissions: options.strip_user_extra_args,
            builtin_tools: options.builtin_tools,
            disallowed_tools: options.disallowed_tools,
            append_system_prompt_file,
            no_session_persistence: options.ephemeral,
        };
        let (process, proc_events) = Process::spawn(&cli, &launch)
            .map_err(|err| AgentError::Other(format!("{}: {err}", cli.path.display())))?;
        let enable_mcp = !options.mcp_tools.is_empty();
        let mcp = McpServer::new(options.mcp_tools);
        let report_edit_problems = options.report_edit_problems;
        let process = Arc::new(process);
        let state = Arc::new(Mutex::new(ConnectionState::default()));
        let (events_tx, events_rx) = async_mpsc::unbounded();

        // Send `initialize` immediately; wait on a background thread and follow with `get_usage`.
        let init_rx = process.request(&initialize_request(enable_mcp));
        {
            let process = process.clone();
            let state = state.clone();
            let events_tx = events_tx.clone();
            thread::Builder::new()
                .name("claude-init".into())
                .spawn(move || finish_initialize(init_rx, &process, &state, &events_tx))?;
        }

        // Pump `ProcessEvent`s into `AgentEvent`s while handling host-side hooks and MCP.
        {
            let process = process.clone();
            let state = state.clone();
            let events_tx = events_tx.clone();
            thread::Builder::new()
                .name("claude-events".into())
                .spawn(move || {
                    let _prompt_path = prompt_path;
                    let mut proc_events = proc_events;
                    while let Some(event) = block_on(proc_events.next()) {
                        let is_exit = matches!(event, ProcessEvent::Exited { .. });
                        if let ProcessEvent::Frame(frame) = &event {
                            match frame.as_ref() {
                                Incoming::Request { id, request } => {
                                    handle_cli_request(
                                        id,
                                        request,
                                        &process,
                                        &state,
                                        &mcp,
                                        report_edit_problems,
                                        &events_tx,
                                    );
                                }
                                Incoming::Cancel { id }
                                    if lock(&state).tool_calls.remove(id).is_some() =>
                                {
                                    let _ =
                                        events_tx.unbounded_send(AgentEvent::McpCallCancelled {
                                            request_id: id.clone(),
                                        });
                                }
                                _ => {}
                            }
                        }
                        let translated = {
                            let mut guard = lock(&state);
                            if is_exit {
                                guard.tool_calls.clear();
                                guard.edit_hooks.clear();
                            }
                            guard.translator.translate(&event)
                        };
                        for agent_event in translated {
                            let is_turn_end = matches!(agent_event, AgentEvent::TurnFinished(_));
                            if matches!(agent_event, AgentEvent::LimitsUpdated(_)) {
                                note_limits_event(&state);
                            }
                            if events_tx.unbounded_send(agent_event).is_err() {
                                return;
                            }
                            if is_turn_end {
                                spawn_post_turn_usage_fetch(&process, &state, &events_tx);
                            }
                        }
                        if is_exit {
                            break;
                        }
                    }
                })?;
        }

        let conn = ClaudeConnection {
            agent_id: AgentId::from(AGENT_ID),
            process,
            state,
            events: events_tx,
        };
        Ok((Box::new(conn), events_rx))
    }

    fn list_sessions(
        &self,
        _settings: &AgentSettings,
        cwd: &Path,
    ) -> Result<Vec<SavedSession>, AgentError> {
        let sessions = crate::transcript::projects_dir()
            .map(|projects| crate::transcript::list(&projects, cwd))
            .unwrap_or_default();
        Ok(sessions)
    }

    fn load_session(
        &self,
        _settings: &AgentSettings,
        cwd: &Path,
        session_id: &str,
    ) -> Result<Session, AgentError> {
        let path = crate::transcript::transcript_path(cwd, session_id).ok_or_else(|| {
            AgentError::Other("Couldn't locate Claude transcripts directory.".into())
        })?;
        crate::transcript::load(&path, cwd.to_path_buf()).map_err(AgentError::Io)
    }

    fn delete_session(
        &self,
        _settings: &AgentSettings,
        cwd: &Path,
        session_id: &str,
    ) -> Result<(), AgentError> {
        let Some(transcript) = crate::transcript::transcript_path(cwd, session_id) else {
            return Ok(());
        };
        let mut paths = Vec::new();
        if transcript.exists() {
            paths.push(transcript.clone());
        }
        let dir = transcript.with_extension("");
        if dir.is_dir() {
            paths.push(dir);
        }
        if paths.is_empty() {
            return Ok(());
        }
        flux_fs::trash(&paths).map_err(|err| AgentError::Other(err.to_string()))
    }

    fn message_parent(
        &self,
        _settings: &AgentSettings,
        cwd: &Path,
        session_id: &str,
        message_uuid: &str,
    ) -> Result<Option<Option<String>>, AgentError> {
        let Some(path) = crate::transcript::transcript_path(cwd, session_id) else {
            return Ok(None);
        };
        match crate::transcript::parent_of(&path, message_uuid) {
            Ok(found) => Ok(found),
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(err) => Err(AgentError::Io(err)),
        }
    }

    fn ask(
        &self,
        settings: &AgentSettings,
        cwd: &Path,
        prompt: &str,
        model: Option<&str>,
        stop: &AtomicBool,
    ) -> Result<String, AgentError> {
        let cli = Cli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let model = model.or(Some("haiku"));
        cli.ask(cwd, prompt, model, stop).map_err(|err| {
            if err == ASK_STOPPED {
                AgentError::Stopped
            } else {
                AgentError::Other(err)
            }
        })
    }

    fn fetch_limits(&self, settings: &AgentSettings) -> Result<Option<RateLimits>, AgentError> {
        let cli = Cli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let cwd = std::env::temp_dir();
        let options = LaunchOptions {
            cwd,
            extra_args: settings.extra_args.clone(),
            extra_env: proxy_env(&settings.proxy),
            no_session_persistence: true,
            ..LaunchOptions::default()
        };
        let (process, _events) = Process::spawn(&cli, &options)?;
        let deadline = Instant::now() + PROBE_LIMITS_TIMEOUT;
        let init_rx = process.request(&HostRequest::Initialize(json!({})));
        let init = recv_with_deadline(init_rx, deadline);
        if !matches!(init, Some(Ok(Ok(_)))) {
            process.close();
            return Err(AgentError::Timeout("Claude didn't answer in time.".into()));
        }
        let mut found = None;
        for attempt in 0..=USAGE_RETRY_BACKOFF.len() {
            if attempt > 0 {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                thread::sleep(USAGE_RETRY_BACKOFF[attempt - 1].min(left));
            }
            if Instant::now() >= deadline {
                break;
            }
            let usage_rx = process.request(&HostRequest::GetUsage);
            match recv_with_deadline(usage_rx, deadline) {
                Some(Ok(Ok(response))) => {
                    if let Some(limits) = rate_limits_from_usage(&response) {
                        found = Some(limits);
                        break;
                    }
                }
                _ => break,
            }
        }
        process.close();
        Ok(found)
    }
}

/// Waits for the answer to `initialize`, then sends the messages written meanwhile: until here a
/// Stop cancels them for good, and the turn it stopped ends here. A refused `initialize` doesn't hold them back.
fn finish_initialize(
    answer: futures::channel::oneshot::Receiver<Result<serde_json::Value, String>>,
    process: &Arc<Process>,
    state: &Arc<Mutex<ConnectionState>>,
    events: &async_mpsc::UnboundedSender<AgentEvent>,
) {
    // Canceled: the process is gone, its exit ends the turn.
    let Ok(answer) = block_on(answer) else {
        return;
    };
    let (ready, stopped) = {
        let mut state = lock(state);
        let ready = answer
            .as_ref()
            .ok()
            .map(|answer| state.translator.translate_initialized(answer));
        state.initialized = true;
        // Under the lock: a message written now goes after these. The process writes from a queue
        // of its own, so nothing here waits for the pipe.
        for (uuid, input) in std::mem::take(&mut state.waiting) {
            let now = input.priority == Some(flux_agent::Priority::Now);
            state.translator.note_user_sent(&uuid, now);
            process.send_user_with_id(&uuid, &input);
        }
        (ready, std::mem::take(&mut state.stopped))
    };
    if let Err(error) = answer {
        eprintln!("flux: claude refused initialize: {error}");
    }
    let has_catalog = ready.is_some();
    let after = [AgentEvent::Interrupted, AgentEvent::Idle];
    let after = after.into_iter().filter(|_| stopped);
    if ready
        .into_iter()
        .chain(after)
        .any(|event| events.unbounded_send(event).is_err())
    {
        return;
    }
    if has_catalog {
        fetch_initial_usage(process, state, events);
    }
}
