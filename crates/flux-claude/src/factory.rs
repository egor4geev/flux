//! Claude Code implementation of [`flux_agent::AgentFactory`] and [`flux_agent::AgentConnection`].
//!
//! Drives the user's `claude` CLI in host mode (`stream-json` + control protocol, ADR-030) and
//! translates its frames, hooks, and in-process MCP server into protocol-agnostic [`AgentEvent`]s.

use std::collections::HashMap;
use std::path::Path;
use std::sync::atomic::AtomicBool;
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;
use serde_json::{Value, json};

use flux_agent::config::{AgentSettings, ProxyConfig, SettingField, SettingKind};
use flux_agent::factory::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus, SessionStartOptions,
    TerminalCommand,
};
use flux_agent::mcp::{self, McpReply, McpServer, ToolOutput};
use flux_agent::region::RouteKey;
use flux_agent::session::{Answer, SavedSession, Session};
use flux_agent::types::{
    AgentDescriptor, AgentIcon, AgentId, Capabilities, EffortOption, InstallOption, ModeOption,
    Priority, RateLimits, SessionCatalog, UserInput,
};

use crate::cli::{ASK_STOPPED, Cli, LaunchOptions};
use crate::process::{Process, ProcessEvent};
use crate::protocol::{self, CliRequest, HostRequest, Incoming};
use crate::translate::{ClaudeTranslator, EDIT_HOOK, TOOLS_HOOK, edited_path, initialize_request};
use crate::types::{Effort, PermissionMode, claude_efforts, claude_modes, rate_limits_from_usage};

/// Stable agent identifier for Claude Code.
pub const AGENT_ID: &str = "claude";

/// How often `get_usage` is retried right after a session starts (the CLI initially answers
/// `rate_limits: null` while fetching).
const USAGE_ATTEMPTS: usize = 4;
const USAGE_RETRY: Duration = Duration::from_secs(3);
/// Total timeout for standalone [`ClaudeFactory::fetch_limits`].
const PROBE_LIMITS_TIMEOUT: Duration = Duration::from_secs(20);
/// How long [`ClaudeFactory::session_catalog`] waits for the answer to `initialize` (0.2 s on a
/// fast machine).
const CATALOG_TIMEOUT: Duration = Duration::from_secs(10);

/// Factory for Claude Code sessions, history, commit messages, and usage limits.
pub struct ClaudeFactory {
    descriptor: AgentDescriptor,
    capabilities: Capabilities,
    settings_schema: Vec<SettingField>,
}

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
                    kind: SettingKind::Bool { default: false },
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
        let append_system_prompt_file = match options.system_prompt_append.as_deref() {
            Some(text) if !text.trim().is_empty() => Some(
                system_prompt_file(options.session_id.as_deref(), text).map_err(AgentError::Io)?,
            ),
            _ => None,
        };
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
            extra_args: if options.strip_user_extra_args {
                Vec::new()
            } else {
                options.settings.extra_args
            },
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
                .spawn(move || {
                    if let Ok(Ok(response)) = block_on(init_rx) {
                        let ready = lock(&state).translator.translate_initialized(&response);
                        if events_tx.unbounded_send(ready).is_err() {
                            return;
                        }
                        for attempt in 0..USAGE_ATTEMPTS {
                            if events_tx.is_closed() {
                                return;
                            }
                            if attempt > 0 {
                                thread::sleep(USAGE_RETRY);
                            }
                            if events_tx.is_closed() {
                                return;
                            }
                            let answer = process.request(&HostRequest::GetUsage);
                            match block_on(answer) {
                                Ok(Ok(response)) => {
                                    if let Some(event) =
                                        ClaudeTranslator::translate_usage(&response)
                                    {
                                        let _ = events_tx.unbounded_send(event);
                                        return;
                                    }
                                }
                                _ => return,
                            }
                        }
                    }
                })?;
        }

        // Pump `ProcessEvent`s into `AgentEvent`s while handling host-side hooks and MCP.
        {
            let process = process.clone();
            let state = state.clone();
            let events_tx = events_tx.clone();
            thread::Builder::new()
                .name("claude-events".into())
                .spawn(move || {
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
                            if events_tx.unbounded_send(agent_event).is_err() {
                                return;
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
        for attempt in 0..USAGE_ATTEMPTS {
            if attempt > 0 {
                let left = deadline.saturating_duration_since(Instant::now());
                if left.is_zero() {
                    break;
                }
                thread::sleep(USAGE_RETRY.min(left));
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

#[derive(Default)]
struct ConnectionState {
    translator: ClaudeTranslator,
    /// CLI request ID -> JSON-RPC call ID for pending Flux/plugin MCP tool calls.
    tool_calls: HashMap<String, Value>,
    /// CLI request ID -> base hook response for pending PostToolUse LSP checks.
    edit_hooks: HashMap<String, Value>,
}

/// Live connection to one running `claude` CLI process.
pub struct ClaudeConnection {
    agent_id: AgentId,
    process: Arc<Process>,
    state: Arc<Mutex<ConnectionState>>,
    events: async_mpsc::UnboundedSender<AgentEvent>,
}

impl AgentConnection for ClaudeConnection {
    fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    fn pid(&self) -> Option<u32> {
        Some(self.process.pid())
    }

    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError> {
        let uuid = self.process.send_user(&input);
        lock(&self.state)
            .translator
            .note_user_sent(&uuid, input.priority == Some(Priority::Now));
        Ok(Some(uuid))
    }

    fn send_shell_context(
        &self,
        command: &str,
        stdout: &str,
        stderr: &str,
        exit_code: Option<i32>,
        answer: bool,
    ) -> Result<(), AgentError> {
        self.process
            .send_context(&crate::shell::input_record(command), false);
        self.process.send_context(
            &crate::shell::output_record(stdout, stderr, exit_code),
            answer,
        );
        lock(&self.state)
            .translator
            .record_quiet(if answer { 1 } else { 2 });
        Ok(())
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::Interrupt);
        Ok(())
    }

    fn cancel_queued(&self, uuid: &str) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::CancelQueued(uuid.to_string()));
        Ok(())
    }

    fn answer(&self, request_id: &str, answer: Answer) -> Result<(), AgentError> {
        let payload = lock(&self.state)
            .translator
            .answer_pending(request_id, &answer);
        if let Some(payload) = payload {
            self.process.respond(request_id, payload);
        }
        Ok(())
    }

    fn answer_tool(&self, request_id: &str, output: ToolOutput) -> Result<(), AgentError> {
        let id = lock(&self.state).tool_calls.remove(request_id);
        if let Some(id) = id {
            self.process.respond(
                request_id,
                json!({ "mcp_response": McpServer::result(&id, &output) }),
            );
        }
        Ok(())
    }

    fn answer_edit_hook(
        &self,
        request_id: &str,
        diagnostics: Option<String>,
    ) -> Result<(), AgentError> {
        let Some(mut response) = lock(&self.state).edit_hooks.remove(request_id) else {
            return Ok(());
        };
        if let Some(problems) = diagnostics.filter(|problems| !problems.trim().is_empty()) {
            let context = match response["hookSpecificOutput"]["additionalContext"].as_str() {
                Some(note) => format!("{note}\n\n{problems}"),
                None => problems,
            };
            response["hookSpecificOutput"] = json!({
                "hookEventName": "PostToolUse",
                "additionalContext": context,
            });
        }
        self.process.respond(request_id, response);
        Ok(())
    }

    fn set_mode(&self, mode_id: &str) -> Result<(), AgentError> {
        let mode = PermissionMode::from_wire(mode_id)
            .ok_or_else(|| AgentError::Other(format!("Unknown Claude mode: {mode_id}")))?;
        send_fire_and_forget(&self.process, HostRequest::SetPermissionMode(mode));
        Ok(())
    }

    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError> {
        send_fire_and_forget(
            &self.process,
            HostRequest::SetModel(model_id.map(str::to_string)),
        );
        Ok(())
    }

    fn set_effort(&self, effort_id: Option<&str>) -> Result<(), AgentError> {
        let effort = effort_id.and_then(Effort::from_wire);
        send_fire_and_forget(&self.process, HostRequest::SetEffort(effort));
        Ok(())
    }

    fn rename(&self, title: &str) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::RenameSession(title.to_string()));
        Ok(())
    }

    fn stop_task(&self, task_id: &str) -> Result<(), AgentError> {
        send_fire_and_forget(&self.process, HostRequest::StopTask(task_id.to_string()));
        Ok(())
    }

    fn refresh_context(&self) -> Result<(), AgentError> {
        let rx = self.process.request(&HostRequest::GetContextUsage);
        let events = self.events.clone();
        let _ = thread::Builder::new()
            .name("claude-context".into())
            .spawn(move || {
                if let Ok(Ok(response)) = block_on(rx)
                    && let Some(event) = ClaudeTranslator::translate_context(&response)
                {
                    let _ = events.unbounded_send(event);
                }
            });
        Ok(())
    }

    fn fetch_limits(&self) -> Result<(), AgentError> {
        let rx = self.process.request(&HostRequest::GetUsage);
        let events = self.events.clone();
        let _ = thread::Builder::new()
            .name("claude-usage".into())
            .spawn(move || {
                if let Ok(Ok(response)) = block_on(rx)
                    && let Some(event) = ClaudeTranslator::translate_usage(&response)
                {
                    let _ = events.unbounded_send(event);
                }
            });
        Ok(())
    }

    fn close(&self) {
        self.process.close();
    }

    fn kill(&self) {
        self.process.kill();
    }
}

fn handle_cli_request(
    id: &str,
    request: &CliRequest,
    process: &Process,
    state: &Mutex<ConnectionState>,
    mcp: &McpServer,
    report_edit_problems: bool,
    events: &async_mpsc::UnboundedSender<AgentEvent>,
) {
    match request {
        CliRequest::CanUseTool(_) => {}
        CliRequest::HookCallback { callback_id, input } if callback_id == EDIT_HOOK => {
            let response = lock(state).translator.hook_response(input);
            let path = edited_path(input).filter(|_| report_edit_problems);
            let Some(path) = path else {
                process.respond(id, response);
                return;
            };
            lock(state).edit_hooks.insert(id.to_string(), response);
            let _ = events.unbounded_send(AgentEvent::EditHook {
                request_id: id.to_string(),
                path,
            });
        }
        CliRequest::HookCallback { callback_id, .. } => {
            let response = if callback_id == TOOLS_HOOK {
                json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PreToolUse",
                        "permissionDecision": "allow",
                        "permissionDecisionReason": "A tool of Flux",
                    },
                })
            } else {
                json!({})
            };
            process.respond(id, response);
        }
        CliRequest::McpMessage { server, message } if server == mcp::SERVER => {
            match mcp.handle(message) {
                McpReply::Respond(response) => {
                    process.respond(id, json!({ "mcp_response": response }));
                }
                McpReply::Notification => {
                    process.respond(
                        id,
                        json!({ "mcp_response": { "jsonrpc": "2.0", "result": {}, "id": 0 } }),
                    );
                }
                McpReply::Call {
                    id: call_id,
                    name,
                    arguments,
                    tool_use_id,
                } => {
                    lock(state).tool_calls.insert(id.to_string(), call_id);
                    let _ = events.unbounded_send(AgentEvent::McpToolCall {
                        request_id: id.to_string(),
                        tool: name,
                        arguments,
                        tool_use_id,
                    });
                }
            }
        }
        CliRequest::McpMessage { server, .. } => {
            process.respond_error(id, &format!("No MCP server {server}"));
        }
        CliRequest::Other { subtype, .. } => match subtype.as_str() {
            "elicitation" => process.respond(id, json!({ "action": "decline" })),
            "request_user_dialog" => process.respond(id, json!({ "behavior": "cancelled" })),
            _ => process.respond_error(id, &format!("Unsupported request: {subtype}")),
        },
    }
}

fn send_fire_and_forget(process: &Process, request: HostRequest) {
    let rx = process.request(&request);
    let _ = thread::Builder::new()
        .name("claude-req".into())
        .spawn(move || {
            if let Ok(Err(error)) = block_on(rx) {
                eprintln!("flux: claude refused {request:?}: {error}");
            }
        });
}

fn proxy_env(proxy: &ProxyConfig) -> Vec<(String, String)> {
    match proxy {
        ProxyConfig::System => Vec::new(),
        ProxyConfig::Custom(url) => {
            let url = url.trim();
            if url.is_empty() {
                Vec::new()
            } else {
                vec![
                    ("HTTPS_PROXY".into(), url.to_string()),
                    ("HTTP_PROXY".into(), url.to_string()),
                    ("ALL_PROXY".into(), url.to_string()),
                ]
            }
        }
        ProxyConfig::Direct => vec![
            ("HTTPS_PROXY".into(), String::new()),
            ("https_proxy".into(), String::new()),
            ("HTTP_PROXY".into(), String::new()),
            ("http_proxy".into(), String::new()),
            ("ALL_PROXY".into(), String::new()),
            ("all_proxy".into(), String::new()),
        ],
    }
}

fn recv_with_deadline<T>(
    mut rx: futures::channel::oneshot::Receiver<T>,
    deadline: Instant,
) -> Option<Result<T, futures::channel::oneshot::Canceled>> {
    loop {
        match rx.try_recv() {
            Ok(Some(value)) => return Some(Ok(value)),
            Ok(None) => {
                if Instant::now() >= deadline {
                    return None;
                }
                thread::sleep(Duration::from_millis(25));
            }
            Err(_) => return Some(Err(futures::channel::oneshot::Canceled)),
        }
    }
}

fn lock<T>(mutex: &Mutex<T>) -> std::sync::MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|err| err.into_inner())
}

/// Writes a session's system prompt addition to a file the CLI reads
/// (`--append-system-prompt-file`: a long text doesn't fit a Windows command line), one per
/// session id, rewritten at each start.
fn system_prompt_file(session_id: Option<&str>, text: &str) -> std::io::Result<std::path::PathBuf> {
    let dir = std::env::temp_dir().join("flux-system-prompts");
    std::fs::create_dir_all(&dir)?;
    let name: String = session_id
        .unwrap_or("session")
        .chars()
        .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
        .collect();
    let path = dir.join(format!("{name}.md"));
    std::fs::write(&path, text)?;
    Ok(path)
}
