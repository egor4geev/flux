//! [`flux_agent::AgentFactory`] and [`flux_agent::AgentConnection`] implementation for ChatGPT
//! over OpenAI Codex CLI (`codex app-server --stdio`).

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use flux_agent::config::{AgentSettings, SelectOption, SettingField, SettingKind};
use flux_agent::factory::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentStatus, SessionStartOptions,
    TerminalCommand,
};
use flux_agent::mcp::ToolOutput;
use flux_agent::mcp_bridge::{McpBridgeServer, McpServerEntry};
use flux_agent::region::RouteKey;
use flux_agent::session::{Answer, SavedSession, Session};
use flux_agent::types::{
    AgentDescriptor, AgentIcon, AgentId, Capabilities, EffortOption, MessageLifecycle, ModeOption,
    ModeRole, ModelOption, Priority, RateLimits, SessionCatalog, SlashCommand, UserInput,
};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;
use serde_json::{Value, json};

use crate::cli::{CodexCli, install_commands, proxy_env_pairs};
use crate::diff::history_file_diffs;
use crate::private::{
    PrivateSession, apply_thread_config, sweep_leftovers_in, sweep_leftovers_once,
};
use crate::process::{AppServerProcess, ProcessEvent, RpcError, SpawnOptions, lock, safe_cwd};
use crate::protocol::{
    AccountInfo, ThreadConfigParams, account_read_params, codex_default_efforts,
    codex_default_modes, collect_efforts_from_models, default_auth_methods, filter_threads_for_cwd,
    initialize_params, mode_role_from_id, model_list_params, parse_account, parse_initialize,
    parse_model_list, parse_rate_limits, parse_skills_list, parse_thread_list,
    parse_thread_metadata, rate_limits_read_params, sandbox_policy_json, skills_list_params,
    thread_delete_params, thread_items_list_params, thread_list_params, thread_name_set_params,
    thread_read_params, thread_resume_params, thread_start_params, thread_turns_list_params,
    thread_unsubscribe_params, turn_interrupt_params, turn_start_params, turn_steer_params,
};
use crate::translate::{CodexTranslator, RequestAction, history_turn_end};

/// Stable agent identifier for ChatGPT via Codex CLI.
pub const CHATGPT_AGENT_ID: &str = "chatgpt";

const INIT_TIMEOUT: Duration = Duration::from_secs(20);
const RPC_TIMEOUT: Duration = Duration::from_secs(30);
const ASK_TIMEOUT: Duration = Duration::from_secs(60);
const LIMITS_COOLDOWN: Duration = Duration::from_secs(60);
const MAX_CATALOG_PAGES: usize = 10;
const MAX_HISTORY_PAGES: usize = 50;

/// [`AgentFactory`] backed by OpenAI Codex CLI (`codex app-server --stdio`).
pub struct CodexFactory {
    descriptor: AgentDescriptor,
    capabilities: Capabilities,
    settings_schema: Vec<SettingField>,
    /// Optional explicit MCP bridge command override `(program, prefix_args)` used by tests;
    /// `None` uses `std::env::current_exe()` (`flux --mcp-bridge <endpoint>`).
    mcp_bridge_override: Option<(String, Vec<String>)>,
    /// Parent of hidden sessions' private directories; `None` uses
    /// [`crate::private::private_root`] (tests pass a temporary one).
    private_root: Option<PathBuf>,
}

impl Default for CodexFactory {
    fn default() -> Self {
        Self::new()
    }
}

impl CodexFactory {
    pub fn new() -> Self {
        Self {
            descriptor: AgentDescriptor {
                id: AgentId::from(CHATGPT_AGENT_ID),
                name: "ChatGPT".into(),
                full_name: "ChatGPT".into(),
                cli_label: "Codex CLI".into(),
                icon: AgentIcon::ChatGpt,
                // Neutral light tint; Part 3 maps `AgentIcon::ChatGpt` to the active theme text
                // color so the monochrome mark adapts to both Flux Night and Flux Day.
                brand_color: 0xE5E7EB,
                process_names: vec!["codex".into()],
                default_blocked_countries: vec!["RU".into()],
                install_commands: install_commands(),
                docs_url: Some("https://developers.openai.com/codex/cli/".into()),
            },
            capabilities: Capabilities {
                rate_limits: true,
                context_usage: true,
                edit_diff_before_accept: false,
                edit_and_resend: false,
                file_rollback: true,
                live_subagents: true,
                shell_context_without_turn: false,
                post_edit_diagnostics_hook: false,
                questions: true,
                plan_approval: false,
                tasks: true,
                background_tasks: false,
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
                    key: "sandbox".into(),
                    label: "Sandbox mode".into(),
                    description: Some("Controls what Codex commands can access on disk.".into()),
                    kind: SettingKind::Select {
                        default: "workspace-write".into(),
                        options: vec![
                            SelectOption {
                                value: "read-only".into(),
                                label: "Read only".into(),
                            },
                            SelectOption {
                                value: "workspace-write".into(),
                                label: "Workspace write".into(),
                            },
                            SelectOption {
                                value: "danger-full-access".into(),
                                label: "Full access".into(),
                            },
                        ],
                    },
                },
                SettingField {
                    key: "approval_policy".into(),
                    label: "Approval policy".into(),
                    description: Some(
                        "When Codex asks before running commands or editing files.".into(),
                    ),
                    kind: SettingKind::Select {
                        default: "on-request".into(),
                        options: vec![
                            SelectOption {
                                value: "untrusted".into(),
                                label: "Ask for untrusted actions".into(),
                            },
                            SelectOption {
                                value: "on-request".into(),
                                label: "On request".into(),
                            },
                            SelectOption {
                                value: "never".into(),
                                label: "Never ask".into(),
                            },
                        ],
                    },
                },
                SettingField {
                    key: "image_generation".into(),
                    label: "Allow image generation".into(),
                    description: Some("Lets ChatGPT generate images inside the chat.".into()),
                    kind: SettingKind::Bool { default: true },
                },
            ],
            mcp_bridge_override: None,
            private_root: None,
        }
    }

    /// Overrides the stdio MCP bridge command (used by integration tests where `current_exe()` is
    /// the test harness binary rather than `flux`).
    pub fn with_mcp_bridge(mut self, program: impl Into<String>, prefix_args: Vec<String>) -> Self {
        self.mcp_bridge_override = Some((program.into(), prefix_args));
        self
    }

    /// Keeps hidden sessions' private directories under `root` (used by tests).
    pub fn with_private_root(mut self, root: impl Into<PathBuf>) -> Self {
        self.private_root = Some(root.into());
        self
    }

    /// Creates a hidden session's private directory, sweeping crashed sessions' leftovers first.
    fn create_private_session(&self) -> std::io::Result<PrivateSession> {
        match &self.private_root {
            Some(root) => {
                sweep_leftovers_in(root);
                PrivateSession::create_in(root)
            }
            None => {
                sweep_leftovers_once();
                PrivateSession::create()
            }
        }
    }

    fn app_server_args(
        &self,
        settings: &AgentSettings,
        strip_user_extra_args: bool,
    ) -> Vec<String> {
        let mut args = vec!["app-server".to_string(), "--stdio".to_string()];
        if !strip_user_extra_args {
            args.extend(settings.extra_args.iter().cloned());
        }
        args
    }

    fn bridge_command(&self) -> Option<(String, Vec<String>)> {
        if let Some(custom) = &self.mcp_bridge_override {
            return Some(custom.clone());
        }
        std::env::current_exe()
            .ok()
            .map(|exe| (exe.to_string_lossy().into_owned(), Vec::new()))
    }
}

impl AgentFactory for CodexFactory {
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
        codex_default_modes()
    }

    fn default_efforts(&self) -> Vec<EffortOption> {
        codex_default_efforts()
    }

    /// Hidden chats run an ephemeral thread in an app-server whose databases and logs live in a
    /// private per-session directory, with memories, shell snapshots and image generation off
    /// (ADR-046, [`crate::private`]).
    fn supports_ephemeral_sessions(&self) -> bool {
        true
    }

    /// Private automation steps run as ephemeral sessions (see
    /// [`Self::supports_ephemeral_sessions`]); nothing of them stays on disk (ADR-046).
    fn supports_private_sessions(&self) -> bool {
        true
    }

    fn probe(&self, settings: &AgentSettings) -> AgentStatus {
        // Leftovers of hidden sessions from a Flux or Codex that died mid-turn.
        sweep_leftovers_once();
        let Some(cli) = CodexCli::locate(settings.executable.as_deref()) else {
            return AgentStatus::Missing;
        };
        let cli_version = cli.version(&settings.proxy).ok();

        let cwd = flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"));
        let spawn = SpawnOptions {
            program: cli.path.clone(),
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(&cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, _events) = match AppServerProcess::spawn(&spawn) {
            Ok(started) => started,
            Err(err) => return AgentStatus::Failed(err.to_string()),
        };

        let init = match run_initialize(&process) {
            Ok(init) => init,
            Err(err) => {
                process.close();
                return AgentStatus::Failed(err.to_string());
            }
        };

        let version = cli_version
            .or(init.cli_version)
            .unwrap_or_else(|| "unknown".to_string());

        // Check actual authentication via `account/read`; local `model/list` alone does not prove
        // sign-in (ADR-046, `PROTOCOL.md`).
        let account =
            match process.request_sync("account/read", account_read_params(false), RPC_TIMEOUT) {
                Ok(Ok(val)) => parse_account(&val),
                Ok(Err(rpc)) => {
                    process.close();
                    return AgentStatus::Failed(rpc.to_string());
                }
                Err(err) => {
                    process.close();
                    return AgentStatus::Failed(err.to_string());
                }
            };

        if !account.authenticated {
            process.close();
            return AgentStatus::SignedOut {
                executable: cli.path,
                version: Some(version),
                auth_methods: default_auth_methods(),
            };
        }

        let (models, _) = fetch_all_models(&process);
        let efforts = collect_efforts_from_models(&models);
        process.close();

        AgentStatus::Ready {
            executable: cli.path,
            version,
            account: account.email.clone(),
            tier: account.tier_label(),
            models,
            modes: codex_default_modes(),
            efforts,
        }
    }

    fn session_catalog(&self, settings: &AgentSettings, cwd: &Path) -> Option<SessionCatalog> {
        let cli = CodexCli::locate(settings.executable.as_deref())?;
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, _events) = AppServerProcess::spawn(&spawn).ok()?;
        let outcome = (|| -> Option<SessionCatalog> {
            run_initialize(&process).ok()?;
            let account = process
                .request_sync("account/read", account_read_params(false), RPC_TIMEOUT)
                .ok()?
                .ok()
                .map(|val| parse_account(&val))?;
            if !account.authenticated {
                return None;
            }
            let (models, default_model) = fetch_all_models(&process);
            let commands = fetch_skills(&process, cwd);
            Some(SessionCatalog {
                models,
                commands,
                default_model,
            })
        })();
        process.close();
        outcome
    }

    fn effective_route(&self, settings: &AgentSettings) -> RouteKey {
        RouteKey::resolve(&settings.proxy, flux_agent::region::system_proxy())
    }

    fn login_command(&self, settings: &AgentSettings) -> Option<TerminalCommand> {
        let cli = CodexCli::locate(settings.executable.as_deref())?;
        Some(TerminalCommand {
            program: cli.path,
            args: vec!["login".into()],
            env: proxy_env_pairs(&settings.proxy),
        })
    }

    fn logout(&self, settings: &AgentSettings) -> Result<(), AgentError> {
        let cli =
            CodexCli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let cwd = flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"));
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(&cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, _events) = AppServerProcess::spawn(&spawn)?;
        let res = (|| {
            run_initialize(&process)?;
            process
                .request_sync("account/logout", json!({}), RPC_TIMEOUT)?
                .map_err(|rpc| AgentError::Protocol(rpc.to_string()))?;
            Ok(())
        })();
        process.close();
        res
    }

    fn terminal_resume_command(
        &self,
        settings: &AgentSettings,
        _cwd: &Path,
        session_id: Option<&str>,
    ) -> Option<TerminalCommand> {
        let cli = CodexCli::locate(settings.executable.as_deref())?;
        let args = match session_id {
            Some(id) if !id.is_empty() => vec!["resume".into(), id.to_string()],
            _ => Vec::new(),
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
        let cli = CodexCli::locate(options.settings.executable.as_deref())
            .ok_or(AgentError::NotInstalled)?;
        let mut args = self.app_server_args(&options.settings, options.strip_user_extra_args);
        let mut extra_env = options.extra_env.clone();
        // ADR-046: a hidden session keeps its databases and logs in a private directory that
        // goes away with it; Flux's own overrides come last so they win over the user's.
        let private = if options.ephemeral {
            let private = self.create_private_session().map_err(AgentError::Io)?;
            args.extend(private.app_server_args());
            extra_env.extend(private.env());
            Some(Arc::new(private))
        } else {
            None
        };

        let (events_tx, events_rx) = async_mpsc::unbounded();

        let (bridge, mcp_entry) = if !options.mcp_tools.is_empty() {
            if let Some((prog, prefix)) = self.bridge_command() {
                let server = McpBridgeServer::start(options.mcp_tools.clone(), events_tx.clone())?;
                let entry = server.server_entry(&prog, &prefix);
                (Some(Arc::new(server)), Some(entry))
            } else {
                (None, None)
            }
        } else {
            (None, None)
        };

        let spawn = SpawnOptions {
            program: cli.path.clone(),
            args,
            cwd: safe_cwd(&options.cwd),
            proxy: options.settings.proxy.clone(),
            extra_env,
        };
        let (process, proc_events) = AppServerProcess::spawn(&spawn)?;

        let desired_mode = options
            .mode
            .clone()
            .or_else(|| options.settings.mode.clone())
            .filter(|m| !m.is_empty())
            .unwrap_or_else(|| "default".to_string());
        let desired_model = options
            .model
            .clone()
            .or_else(|| options.settings.model.clone())
            .filter(|m| !m.is_empty());
        let desired_effort = options
            .effort
            .clone()
            .or_else(|| options.settings.effort.clone())
            .filter(|e| !e.is_empty());

        let policy = SessionPolicy::from_options(&options);
        let mut translator = CodexTranslator::new();
        translator.set_cwd(options.cwd.clone());
        apply_mode_to_translator(&mut translator, &desired_mode, policy.strip_user_extra_args);

        let state = Arc::new(Mutex::new(ConnectionState {
            thread_id: None,
            init_failed: false,
            next_msg_id: 1,
            queued: Vec::new(),
            active_model: desired_model.clone(),
            active_effort: desired_effort.clone(),
            active_mode: desired_mode.clone(),
            policy: policy.clone(),
            translator,
            last_limits_fetch: None,
            // A resumed thread already has its name or its first prompt for one.
            titled: options.resume && options.session_id.is_some(),
        }));

        let conn = CodexConnection {
            agent_id: self.descriptor.id.clone(),
            process: process.clone(),
            state: state.clone(),
            bridge: bridge.clone(),
            events_tx: events_tx.clone(),
            private: private.clone(),
        };

        // Background handshake (`initialize` -> `initialized` -> `account/read` -> `model/list` +
        // `skills/list` -> `thread/start` or `thread/resume` -> drain queued commands -> limits).
        {
            let process = process.clone();
            let state = state.clone();
            let events_tx = events_tx.clone();
            let cwd = options.cwd.clone();
            // An ephemeral thread is never saved, so a hidden session always starts a new one.
            let resume_id = options
                .resume
                .then_some(options.session_id.clone())
                .flatten()
                .filter(|_| private.is_none());
            let developer_instructions = options.system_prompt_append.clone();
            let private = private.clone();
            thread::Builder::new()
                .name("codex-init".into())
                .spawn(move || {
                    run_handshake(
                        &process,
                        &state,
                        &events_tx,
                        &cwd,
                        resume_id.as_deref(),
                        developer_instructions.as_deref(),
                        mcp_entry.as_ref(),
                        private.as_deref(),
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
            let private = private.clone();
            thread::Builder::new()
                .name("codex-events".into())
                .spawn(move || {
                    let mut proc_events = proc_events;
                    while let Some(event) = block_on(proc_events.next()) {
                        match event {
                            ProcessEvent::Notification { method, params } => {
                                // An approved command ended: compare the project with the state
                                // recorded before it ran (off the lock).
                                let snapshot = (method == "item/completed")
                                    .then(|| lock(&state).translator.take_command_snapshot(&params))
                                    .flatten();
                                if let Some((item, snapshot)) = snapshot {
                                    let changes = snapshot.changes();
                                    lock(&state).translator.put_command_changes(item, changes);
                                }
                                let mapped = {
                                    let mut guard = lock(&state);
                                    let mapped =
                                        guard.translator.translate_notification(&method, &params);
                                    if mapped
                                        .iter()
                                        .any(|ev| matches!(ev, AgentEvent::TitleUpdated(_)))
                                    {
                                        guard.titled = true;
                                    }
                                    mapped
                                };
                                if let Some(private) = &private {
                                    private.discard_generated_image(&method, &params);
                                }
                                let turn_done = mapped
                                    .iter()
                                    .any(|ev| matches!(ev, AgentEvent::TurnFinished(_)));
                                for ev in mapped {
                                    let _ = events_tx.unbounded_send(ev);
                                }
                                if turn_done {
                                    spawn_limits_fetch(
                                        process.clone(),
                                        state.clone(),
                                        events_tx.clone(),
                                        false,
                                    );
                                }
                            }
                            ProcessEvent::Request { id, method, params } => {
                                handle_server_request(
                                    &process, &state, &events_tx, id, &method, &params,
                                );
                            }
                            ProcessEvent::Exited { code, stderr } => {
                                if let Some(ref b) = bridge {
                                    b.stop();
                                }
                                if let Some(private) = &private {
                                    private.remove();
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
        let cli =
            CodexCli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, _events) = AppServerProcess::spawn(&spawn)?;
        let res = (|| {
            run_initialize(&process)?;
            let account = process
                .request_sync("account/read", account_read_params(false), RPC_TIMEOUT)?
                .map_err(|rpc| AgentError::Protocol(rpc.to_string()))?;
            if !parse_account(&account).authenticated {
                return Err(AgentError::AuthRequired);
            }
            let mut all = Vec::new();
            let mut cursor: Option<String> = None;
            for _ in 0..MAX_HISTORY_PAGES {
                let page_val = process
                    .request_sync(
                        "thread/list",
                        thread_list_params(cwd, cursor.as_deref()),
                        RPC_TIMEOUT,
                    )?
                    .map_err(rpc_to_agent_error)?;
                let page = parse_thread_list(&page_val);
                all.extend(page.threads);
                cursor = page.next_cursor;
                if cursor.is_none() {
                    break;
                }
            }
            Ok(filter_threads_for_cwd(
                all,
                cwd,
                self.descriptor.id.as_str(),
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
        let cli =
            CodexCli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, _events) = AppServerProcess::spawn(&spawn)?;
        let res = (|| -> Result<Session, AgentError> {
            let init = run_initialize(&process)?;

            // Read thread metadata without full-history hydration (avoids deprecation notices,
            // `PROTOCOL.md`).
            let read_val = process
                .request_sync("thread/read", thread_read_params(session_id), RPC_TIMEOUT)?
                .map_err(rpc_to_agent_error)?;
            let meta = parse_thread_metadata(&read_val);

            // Page turns in ascending chronological order.
            let mut turns = Vec::new();
            let mut turn_cursor: Option<String> = None;
            for _ in 0..MAX_HISTORY_PAGES {
                let turns_val = process
                    .request_sync(
                        "thread/turns/list",
                        thread_turns_list_params(session_id, turn_cursor.as_deref()),
                        RPC_TIMEOUT,
                    )?
                    .map_err(rpc_to_agent_error)?;
                for turn in turns_val["data"].as_array().into_iter().flatten() {
                    if turn["id"].as_str().is_some_and(|id| !id.is_empty()) {
                        turns.push((turn.clone(), Vec::<Value>::new()));
                    }
                }
                turn_cursor = turns_val["nextCursor"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                if turn_cursor.is_none() {
                    break;
                }
            }

            let mut session = Session::new(
                self.descriptor.id.clone(),
                meta.cwd.clone().unwrap_or_else(|| cwd.to_path_buf()),
            );
            session.info.session_id = Some(session_id.to_string());
            session.info.title = meta.title;
            session.info.model = meta.model;
            session.info.effort = meta.effort;
            session.info.available_modes = codex_default_modes();
            session.info.available_efforts = codex_default_efforts();

            // Page items for each turn in ascending order.
            for (turn, items) in &mut turns {
                let turn_id = turn["id"].as_str();
                let mut item_cursor: Option<String> = None;
                for _ in 0..MAX_HISTORY_PAGES {
                    let mut items_val = process
                        .request_sync(
                            "thread/items/list",
                            thread_items_list_params(session_id, turn_id, item_cursor.as_deref()),
                            RPC_TIMEOUT,
                        )?
                        .map_err(rpc_to_agent_error)?;
                    if let Value::Array(rows) = items_val["data"].take() {
                        items.extend(rows.into_iter().map(|mut row| {
                            row.as_object_mut()
                                .and_then(|object| object.remove("item"))
                                .unwrap_or(row)
                        }));
                    }
                    item_cursor = items_val["nextCursor"]
                        .as_str()
                        .filter(|s| !s.is_empty())
                        .map(str::to_string);
                    if item_cursor.is_none() {
                        break;
                    }
                }
            }

            let mut translator = CodexTranslator::for_replay(history_file_diffs(
                turns.iter().rev().flat_map(|(_, items)| items.iter().rev()),
            ));
            translator.set_cwd(session.info.cwd.clone());
            translator.set_main_thread_id(session_id);
            translator.set_codex_home(init.codex_home);
            for (turn, items) in turns {
                for item in items {
                    for ev in translator.translate_history_item(&item) {
                        session.apply_event(ev);
                    }
                }
                if let Some(event) = history_turn_end(&turn) {
                    session.apply_event(event);
                }
            }
            session.finish_restore();
            Ok(session)
        })();
        process.close();
        res
    }

    fn delete_session(
        &self,
        settings: &AgentSettings,
        cwd: &Path,
        session_id: &str,
    ) -> Result<(), AgentError> {
        let cli =
            CodexCli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, _events) = AppServerProcess::spawn(&spawn)?;
        let res = (|| {
            run_initialize(&process)?;
            process
                .request_sync(
                    "thread/delete",
                    thread_delete_params(session_id),
                    RPC_TIMEOUT,
                )?
                .map_err(rpc_to_agent_error)?;
            Ok(())
        })();
        process.close();
        res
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
        let cli =
            CodexCli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, mut proc_events) = AppServerProcess::spawn(&spawn)?;

        let outcome = (|| -> Result<String, AgentError> {
            run_initialize(&process)?;
            if stop.load(Ordering::Relaxed) {
                return Err(AgentError::Stopped);
            }
            let account = process
                .request_sync("account/read", account_read_params(false), RPC_TIMEOUT)?
                .map_err(rpc_to_agent_error)?;
            if !parse_account(&account).authenticated {
                return Err(AgentError::AuthRequired);
            }

            // Internal one-shot ephemeral thread for short utility prompts (e.g. commit messages):
            // strictly read-only, no approvals, no MCP servers, image generation disabled.
            let start_val = process
                .request_sync(
                    "thread/start",
                    thread_start_params(&ThreadConfigParams {
                        cwd,
                        ephemeral: true,
                        model,
                        sandbox: "read-only",
                        approval_policy: "never",
                        developer_instructions: Some(
                            "Answer the prompt directly in plain text. Do not run tools or edit files.",
                        ),
                        mcp_server: None,
                        additional_dirs: &[],
                        image_generation: false,
                    }),
                    RPC_TIMEOUT,
                )?
                .map_err(rpc_to_agent_error)?;
            let thread_id = parse_thread_metadata(&start_val).thread_id;
            if thread_id.is_empty() {
                return Err(AgentError::Protocol(
                    "Codex returned empty thread id".into(),
                ));
            }
            if stop.load(Ordering::Relaxed) {
                return Err(AgentError::Stopped);
            }

            let input = UserInput {
                text: prompt.to_string(),
                images: Vec::new(),
                priority: None,
            };
            let turn_val = process
                .request_sync(
                    "turn/start",
                    turn_start_params(
                        &thread_id,
                        &input,
                        model,
                        None,
                        Some("never"),
                        Some(&sandbox_policy_json("read-only", &[])),
                        None,
                    ),
                    RPC_TIMEOUT,
                )?
                .map_err(rpc_to_agent_error)?;
            let turn_id = turn_val["turn"]["id"]
                .as_str()
                .unwrap_or_default()
                .to_string();

            let mut streamed = String::new();
            let mut completed_text: Option<String> = None;
            let deadline = Instant::now() + ASK_TIMEOUT;

            loop {
                while let Ok(ev) = proc_events.try_recv() {
                    match ev {
                        ProcessEvent::Notification { method, params } => {
                            if params["threadId"].as_str().is_some_and(|t| t != thread_id) {
                                continue;
                            }
                            match method.as_str() {
                                "item/agentMessage/delta" => {
                                    if let Some(delta) = params["delta"].as_str() {
                                        streamed.push_str(delta);
                                    }
                                }
                                "item/completed" => {
                                    let item = &params["item"];
                                    if item["type"].as_str() == Some("agentMessage")
                                        && let Some(text) = item["text"].as_str()
                                        && !text.is_empty()
                                    {
                                        completed_text = Some(text.to_string());
                                    }
                                }
                                "turn/completed" => {
                                    let turn = &params["turn"];
                                    for item in turn["items"].as_array().into_iter().flatten() {
                                        if item["type"].as_str() == Some("agentMessage")
                                            && let Some(text) = item["text"].as_str()
                                            && !text.is_empty()
                                        {
                                            completed_text = Some(text.to_string());
                                        }
                                    }
                                    let status = turn["status"].as_str().unwrap_or("completed");
                                    if status == "interrupted" {
                                        return Err(AgentError::Stopped);
                                    }
                                    if status == "failed" {
                                        let msg = turn["error"]["message"]
                                            .as_str()
                                            .unwrap_or("Codex ask failed");
                                        return Err(AgentError::Protocol(msg.to_string()));
                                    }
                                    let answer = completed_text.unwrap_or(streamed);
                                    return Ok(answer.trim().to_string());
                                }
                                _ => {}
                            }
                        }
                        ProcessEvent::Request { id, method, .. } => {
                            // One-shot ask must never run tools or grant permissions.
                            let reply = match method.as_str() {
                                "item/fileChange/requestApproval"
                                | "item/commandExecution/requestApproval" => {
                                    json!({ "decision": "decline" })
                                }
                                "item/permissions/requestApproval" => {
                                    json!({ "permissions": {}, "scope": "turn" })
                                }
                                "item/tool/requestUserInput" => json!({ "answers": {} }),
                                _ => json!({ "action": "decline" }),
                            };
                            let _ = process.respond(&id, reply);
                        }
                        ProcessEvent::Exited { .. } => {
                            return Err(AgentError::Protocol(
                                "Codex app-server exited during ask".into(),
                            ));
                        }
                        ProcessEvent::Barrier(done) => {
                            let _ = done.send(());
                        }
                    }
                }
                if stop.load(Ordering::Relaxed) {
                    if !turn_id.is_empty() {
                        let _ = process.request_sync(
                            "turn/interrupt",
                            turn_interrupt_params(&thread_id, &turn_id),
                            Duration::from_secs(2),
                        );
                    }
                    return Err(AgentError::Stopped);
                }
                if Instant::now() >= deadline {
                    if !turn_id.is_empty() {
                        let _ = process.request_sync(
                            "turn/interrupt",
                            turn_interrupt_params(&thread_id, &turn_id),
                            Duration::from_secs(2),
                        );
                    }
                    return Err(AgentError::Timeout("Codex ask timed out".into()));
                }
                thread::sleep(Duration::from_millis(20));
            }
        })();

        process.close();
        outcome
    }

    fn fetch_limits(&self, settings: &AgentSettings) -> Result<Option<RateLimits>, AgentError> {
        let cli =
            CodexCli::locate(settings.executable.as_deref()).ok_or(AgentError::NotInstalled)?;
        let cwd = flux_platform::paths::home().unwrap_or_else(|| PathBuf::from("/"));
        let spawn = SpawnOptions {
            program: cli.path,
            args: self.app_server_args(settings, true),
            cwd: safe_cwd(&cwd),
            proxy: settings.proxy.clone(),
            extra_env: Vec::new(),
        };
        let (process, _events) = AppServerProcess::spawn(&spawn)?;
        let res = (|| {
            run_initialize(&process)?;
            let account = process
                .request_sync("account/read", account_read_params(false), RPC_TIMEOUT)?
                .map_err(rpc_to_agent_error)?;
            if !parse_account(&account).authenticated {
                return Err(AgentError::AuthRequired);
            }
            match process.request_sync(
                "account/rateLimits/read",
                rate_limits_read_params(),
                RPC_TIMEOUT,
            )? {
                Ok(val) => Ok(parse_rate_limits(&val)),
                // Missing quotas (e.g. API-key account) stay unknown (`PROTOCOL.md`).
                Err(rpc) if rpc.code == -32600 => Ok(None),
                Err(rpc) => Err(rpc_to_agent_error(rpc)),
            }
        })();
        process.close();
        res
    }
}

// --- Session policy & live connection ---

#[derive(Debug, Clone)]
struct SessionPolicy {
    configured_sandbox: String,
    configured_approval: String,
    image_generation: bool,
    additional_dirs: Vec<PathBuf>,
    strip_user_extra_args: bool,
    read_only_forced: bool,
}

impl SessionPolicy {
    fn from_options(options: &SessionStartOptions) -> Self {
        let strip = options.strip_user_extra_args;
        let read_only_forced = strip
            && options
                .builtin_tools
                .as_deref()
                .is_some_and(|tools| tools.is_empty());

        let raw_sandbox = match options.settings.custom_str("sandbox", "workspace-write") {
            "read-only" => "read-only",
            "danger-full-access" if !strip => "danger-full-access",
            _ => "workspace-write",
        };
        let configured_sandbox = if read_only_forced {
            "read-only".to_string()
        } else {
            raw_sandbox.to_string()
        };

        let raw_approval = match options.settings.custom_str("approval_policy", "on-request") {
            "untrusted" => "untrusted",
            "never" if !strip => "never",
            _ => "on-request",
        };
        let configured_approval = if read_only_forced {
            "untrusted".to_string()
        } else {
            raw_approval.to_string()
        };

        let image_generation =
            !read_only_forced && options.settings.custom_bool("image_generation", true);

        Self {
            configured_sandbox,
            configured_approval,
            image_generation,
            additional_dirs: options.additional_dirs.clone(),
            strip_user_extra_args: strip,
            read_only_forced,
        }
    }

    fn effective_sandbox_and_approval(&self, mode_id: &str) -> (&str, &str) {
        if self.read_only_forced {
            return ("read-only", "untrusted");
        }
        match mode_role_from_id(mode_id) {
            ModeRole::Plan => ("read-only", "untrusted"),
            ModeRole::BypassPermissions if !self.strip_user_extra_args => {
                (&self.configured_sandbox, "never")
            }
            // "Ask before edits" in a chat is Codex's own Read Only preset: it reads and runs the
            // commands that only read; an edit, or a command that writes, waits for the user's
            // answer (in `workspace-write` Codex edits the project unasked). Automations keep the
            // configured sandbox: their Default runs are answered by Flux's checks, and an approved
            // escalation would run outside the sandbox.
            ModeRole::Default if !self.strip_user_extra_args => {
                let approval = match self.configured_approval.as_str() {
                    "never" => "on-request",
                    other => other,
                };
                ("read-only", approval)
            }
            ModeRole::AcceptEdits => (&self.configured_sandbox, &self.configured_approval),
            _ => (&self.configured_sandbox, &self.configured_approval),
        }
    }
}

fn apply_mode_to_translator(
    translator: &mut CodexTranslator,
    mode_id: &str,
    strip_user_extra_args: bool,
) {
    let role = mode_role_from_id(mode_id);
    let bypass = !strip_user_extra_args && role == ModeRole::BypassPermissions;
    let accept_edits = !strip_user_extra_args && role == ModeRole::AcceptEdits;
    translator.set_bypass_permissions(bypass);
    translator.set_auto_approve_edits(accept_edits);
}

enum QueuedCommand {
    Send { uuid: String, input: UserInput },
    Rename(String),
}

struct ConnectionState {
    thread_id: Option<String>,
    init_failed: bool,
    next_msg_id: u64,
    queued: Vec<QueuedCommand>,
    active_model: Option<String>,
    active_effort: Option<String>,
    active_mode: String,
    policy: SessionPolicy,
    translator: CodexTranslator,
    last_limits_fetch: Option<Instant>,
    /// The chat has a name (Codex's, the user's, or the first prompt's): the next prompt doesn't
    /// name it again.
    titled: bool,
}

struct CodexConnection {
    agent_id: AgentId,
    process: Arc<AppServerProcess>,
    state: Arc<Mutex<ConnectionState>>,
    bridge: Option<Arc<McpBridgeServer>>,
    events_tx: async_mpsc::UnboundedSender<AgentEvent>,
    /// A hidden session's private state directory, removed once the app-server is gone.
    private: Option<Arc<PrivateSession>>,
}

impl AgentConnection for CodexConnection {
    fn agent_id(&self) -> &AgentId {
        &self.agent_id
    }

    fn pid(&self) -> Option<u32> {
        Some(self.process.pid())
    }

    fn send(&self, input: UserInput) -> Result<Option<String>, AgentError> {
        let (thread_id, uuid) = {
            let mut guard = lock(&self.state);
            if guard.init_failed {
                return Err(AgentError::Protocol(
                    "Codex session failed to initialize".into(),
                ));
            }
            let uuid = format!("codex-msg-{}", guard.next_msg_id);
            guard.next_msg_id += 1;
            guard.translator.note_user_prompt(&input.text);
            if !guard.titled
                && let Some(title) = prompt_title(&input.text)
            {
                // Codex doesn't name a chat itself: until it's renamed, its first prompt is its
                // name, as Codex's own list shows an unnamed thread (tabs, the console, Flux Remote).
                guard.titled = true;
                let _ = self
                    .events_tx
                    .unbounded_send(AgentEvent::TitleUpdated(title));
            }
            match guard.thread_id.clone() {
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
        dispatch_send(
            &self.process,
            &self.state,
            &self.events_tx,
            thread_id,
            uuid.clone(),
            input,
        )?;
        Ok(Some(uuid))
    }

    fn interrupt(&self) -> Result<(), AgentError> {
        let (thread_id, active_turn_id) = {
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
            for ev in guard.translator.clear_pending(true) {
                let _ = self.events_tx.unbounded_send(ev);
            }
            (
                guard.thread_id.clone(),
                guard.translator.active_turn_id().map(str::to_string),
            )
        };
        if let (Some(thread_id), Some(turn_id)) = (thread_id, active_turn_id) {
            let process = self.process.clone();
            let _ = thread::Builder::new()
                .name("codex-interrupt".into())
                .spawn(move || {
                    let _ = process.request_sync(
                        "turn/interrupt",
                        turn_interrupt_params(&thread_id, &turn_id),
                        Duration::from_secs(5),
                    );
                });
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
        let mode = {
            let mut guard = lock(&self.state);
            let strip = guard.policy.strip_user_extra_args;
            let effective_mode =
                if strip && mode_role_from_id(mode_id) == ModeRole::BypassPermissions {
                    "default".to_string()
                } else {
                    mode_id.to_string()
                };
            guard.active_mode = effective_mode.clone();
            apply_mode_to_translator(&mut guard.translator, &effective_mode, strip);
            effective_mode
        };
        let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
            models: None,
            modes: None,
            efforts: None,
            current_model: None,
            current_mode: Some(mode),
            current_effort: None,
        });
        Ok(())
    }

    fn set_model(&self, model_id: Option<&str>) -> Result<(), AgentError> {
        let updated = model_id.filter(|s| !s.is_empty()).map(str::to_string);
        lock(&self.state).active_model = updated.clone();
        if let Some(model) = updated {
            let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
                models: None,
                modes: None,
                efforts: None,
                current_model: Some(model),
                current_mode: None,
                current_effort: None,
            });
        }
        Ok(())
    }

    fn set_effort(&self, effort_id: Option<&str>) -> Result<(), AgentError> {
        let updated = effort_id.filter(|s| !s.is_empty()).map(str::to_string);
        lock(&self.state).active_effort = updated.clone();
        if let Some(effort) = updated {
            let _ = self.events_tx.unbounded_send(AgentEvent::ConfigUpdated {
                models: None,
                modes: None,
                efforts: None,
                current_model: None,
                current_mode: None,
                current_effort: Some(effort),
            });
        }
        Ok(())
    }

    fn rename(&self, title: &str) -> Result<(), AgentError> {
        let title = title.trim().to_string();
        if title.is_empty() {
            return Ok(());
        }
        let thread_id = {
            let mut guard = lock(&self.state);
            guard.titled = true;
            match guard.thread_id.clone() {
                Some(id) => id,
                None => {
                    guard.queued.push(QueuedCommand::Rename(title));
                    return Ok(());
                }
            }
        };
        dispatch_rename(&self.process, &self.events_tx, thread_id, title);
        Ok(())
    }

    fn fetch_limits(&self) -> Result<(), AgentError> {
        spawn_limits_fetch(
            self.process.clone(),
            self.state.clone(),
            self.events_tx.clone(),
            true,
        );
        Ok(())
    }

    fn close(&self) {
        if let Some(thread_id) = lock(&self.state).thread_id.clone() {
            let _ = self.process.request_sync(
                "thread/unsubscribe",
                thread_unsubscribe_params(&thread_id),
                Duration::from_millis(1500),
            );
        }
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.close();
        if let Some(private) = &self.private {
            private.remove();
        }
    }

    fn kill(&self) {
        if let Some(bridge) = &self.bridge {
            bridge.stop();
        }
        self.process.kill();
        if let Some(private) = &self.private {
            private.remove();
        }
    }
}

// --- Background helpers ---

fn run_initialize(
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

fn fetch_all_models(process: &AppServerProcess) -> (Vec<ModelOption>, Option<String>) {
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

fn fetch_skills(process: &AppServerProcess, cwd: &Path) -> Vec<SlashCommand> {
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
fn run_handshake(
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
    let (sandbox, approval_policy) = policy.effective_sandbox_and_approval(&active_mode);
    let thread_cfg = ThreadConfigParams {
        cwd,
        ephemeral: private.is_some(),
        model: desired_model.as_deref(),
        sandbox,
        approval_policy,
        developer_instructions,
        mcp_server,
        additional_dirs: &policy.additional_dirs,
        image_generation: policy.image_generation,
    };

    let thread_res = match resume_id {
        Some(id) => process.request_sync(
            "thread/resume",
            thread_resume_params(id, &thread_cfg),
            RPC_TIMEOUT,
        ),
        None => {
            let mut params = thread_start_params(&thread_cfg);
            if private.is_some() {
                apply_thread_config(&mut params);
            }
            process.request_sync("thread/start", params, RPC_TIMEOUT)
        }
    };

    let meta = match thread_res {
        Ok(Ok(val)) => parse_thread_metadata(&val),
        Ok(Err(rpc)) => return fail_handshake(state, events_tx, rpc.to_string()),
        Err(err) => return fail_handshake(state, events_tx, err.to_string()),
    };

    if meta.thread_id.is_empty() {
        return fail_handshake(state, events_tx, "Codex returned empty thread id".into());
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
    loop {
        let queued = {
            let mut guard = lock(state);
            if guard.queued.is_empty() {
                guard.thread_id = Some(thread_id.clone());
                break;
            }
            std::mem::take(&mut guard.queued)
        };
        for cmd in queued {
            match cmd {
                QueuedCommand::Rename(title) => {
                    dispatch_rename(process, events_tx, thread_id.clone(), title);
                }
                QueuedCommand::Send { uuid, input } => {
                    if dispatch_send(
                        process,
                        state,
                        events_tx,
                        thread_id.clone(),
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

    spawn_limits_fetch(process.clone(), state.clone(), events_tx.clone(), false);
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
        kind: "codex_init_failed".into(),
        text: message,
    }));
    let _ = events_tx.unbounded_send(AgentEvent::Idle);
}

fn dispatch_send(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    thread_id: String,
    uuid: String,
    input: UserInput,
) -> Result<(), AgentError> {
    let process = process.clone();
    let state = state.clone();
    let events_tx = events_tx.clone();
    thread::Builder::new()
        .name("codex-turn".into())
        .spawn(move || {
            let (active_turn, model, effort, approval_policy, sandbox_policy) = {
                let guard = lock(&state);
                let (sandbox, approval) = guard
                    .policy
                    .effective_sandbox_and_approval(&guard.active_mode);
                (
                    guard.translator.active_turn_id().map(str::to_string),
                    guard.active_model.clone(),
                    guard.active_effort.clone(),
                    approval.to_string(),
                    sandbox_policy_json(sandbox, &guard.policy.additional_dirs),
                )
            };

            if let Some(turn_id) = active_turn {
                if input.priority == Some(Priority::Now) {
                    let _ = process.request_sync(
                        "turn/interrupt",
                        turn_interrupt_params(&thread_id, &turn_id),
                        Duration::from_secs(5),
                    );
                } else {
                    match process.request_sync(
                        "turn/steer",
                        turn_steer_params(&thread_id, &turn_id, &input),
                        RPC_TIMEOUT,
                    ) {
                        Ok(Ok(_)) => {
                            let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                                uuid,
                                state: MessageLifecycle::Started,
                            });
                            return;
                        }
                        // Inactive turn race (`PROTOCOL.md`): fall through to `turn/start`.
                        Ok(Err(rpc)) if rpc.code == -32600 => {}
                        Ok(Err(rpc)) => {
                            report_turn_start_error(&events_tx, uuid, rpc.to_string());
                            return;
                        }
                        Err(err) => {
                            report_turn_start_error(&events_tx, uuid, err.to_string());
                            return;
                        }
                    }
                }
            }

            let params = turn_start_params(
                &thread_id,
                &input,
                model.as_deref(),
                effort.as_deref(),
                Some(&approval_policy),
                Some(&sandbox_policy),
                None,
            );
            match process.request_sync("turn/start", params, RPC_TIMEOUT) {
                Ok(Ok(val)) => {
                    if let Some(tid) = val["turn"]["id"].as_str().filter(|s| !s.is_empty()) {
                        let mut guard = lock(&state);
                        if guard.translator.active_turn_id().is_none() {
                            guard.translator.set_active_turn_id(Some(tid.to_string()));
                        }
                    }
                    let _ = events_tx.unbounded_send(AgentEvent::UserLifecycle {
                        uuid,
                        state: MessageLifecycle::Started,
                    });
                }
                Ok(Err(rpc)) => report_turn_start_error(&events_tx, uuid, rpc.to_string()),
                Err(err) => report_turn_start_error(&events_tx, uuid, err.to_string()),
            }
        })
        .map_err(AgentError::Io)?;
    Ok(())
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

/// The longest name a first prompt gives a chat, in characters.
const PROMPT_TITLE_CHARS: usize = 100;

/// A chat's name from its first prompt: the prompt's first non-empty line, at most
/// [`PROMPT_TITLE_CHARS`] characters.
fn prompt_title(text: &str) -> Option<String> {
    let line = text.lines().map(str::trim).find(|line| !line.is_empty())?;
    if line.chars().count() <= PROMPT_TITLE_CHARS {
        return Some(line.to_string());
    }
    let cut: String = line.chars().take(PROMPT_TITLE_CHARS).collect();
    Some(format!("{}…", cut.trim_end()))
}

fn dispatch_rename(
    process: &Arc<AppServerProcess>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    thread_id: String,
    title: String,
) {
    let process = process.clone();
    let events_tx = events_tx.clone();
    let _ = thread::Builder::new()
        .name("codex-rename".into())
        .spawn(move || {
            if let Ok(Ok(_)) = process.request_sync(
                "thread/name/set",
                thread_name_set_params(&thread_id, &title),
                Duration::from_secs(10),
            ) {
                let _ = events_tx.unbounded_send(AgentEvent::TitleUpdated(title));
            }
        });
}

fn handle_server_request(
    process: &Arc<AppServerProcess>,
    state: &Arc<Mutex<ConnectionState>>,
    events_tx: &async_mpsc::UnboundedSender<AgentEvent>,
    id: Value,
    method: &str,
    params: &Value,
) {
    let known = matches!(
        method,
        "item/fileChange/requestApproval"
            | "item/commandExecution/requestApproval"
            | "item/permissions/requestApproval"
            | "item/tool/requestUserInput"
            | "mcpServer/elicitation/request"
    );
    if !known {
        let _ = process.respond_error(&id, -32601, &format!("Unsupported method: {method}"));
        return;
    }
    // An approved command runs outside the sandbox, where Codex reports no file changes: the
    // project's state is recorded before it can run, so the turn knows what it changed. Taken off
    // the lock — git may take a moment.
    let snapshot = (method == "item/commandExecution/requestApproval"
        && !lock(state).translator.auto_approves_commands())
    .then(|| params["cwd"].as_str().filter(|cwd| !cwd.is_empty()))
    .flatten()
    .and_then(|cwd| crate::worktree::Snapshot::take(Path::new(cwd)));
    let action = {
        let mut guard = lock(state);
        if let (Some(snapshot), Some(item)) = (snapshot, params["itemId"].as_str()) {
            guard
                .translator
                .keep_command_snapshot(item.to_string(), snapshot);
        }
        guard.translator.translate_request(id, method, params)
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
    process: Arc<AppServerProcess>,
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
        .name("codex-limits".into())
        .spawn(move || {
            if let Ok(Ok(val)) = process.request_sync(
                "account/rateLimits/read",
                rate_limits_read_params(),
                Duration::from_secs(15),
            ) && let Some(limits) = parse_rate_limits(&val)
            {
                let _ = events_tx.unbounded_send(AgentEvent::LimitsUpdated(limits));
            }
        });
}

fn rpc_to_agent_error(rpc: RpcError) -> AgentError {
    if rpc.is_auth_required() {
        AgentError::AuthRequired
    } else {
        AgentError::Protocol(rpc.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_first_prompt_names_a_chat_by_its_first_line() {
        assert_eq!(
            prompt_title("  \n Fix the login bug\nDetails…"),
            Some("Fix the login bug".into())
        );
        assert_eq!(prompt_title(" \n\t"), None);
        let long = "слово ".repeat(40);
        let title = prompt_title(&long).unwrap();
        assert!(title.ends_with('…'));
        assert_eq!(title.chars().count(), PROMPT_TITLE_CHARS + 1);
    }

    #[test]
    fn hidden_sessions_are_supported_for_chats_and_private_steps() {
        let factory = CodexFactory::new();
        assert!(factory.supports_ephemeral_sessions());
        assert!(factory.supports_private_sessions());
    }

    #[test]
    fn flow_session_policy_strips_dangerous_user_settings() {
        let mut settings = AgentSettings::default();
        settings
            .custom
            .insert("sandbox".into(), json!("danger-full-access"));
        settings
            .custom
            .insert("approval_policy".into(), json!("never"));
        settings
            .custom
            .insert("image_generation".into(), json!(true));

        let flow_opts = SessionStartOptions {
            settings: settings.clone(),
            strip_user_extra_args: true,
            builtin_tools: Some(Vec::new()),
            ..SessionStartOptions::default()
        };
        let policy = SessionPolicy::from_options(&flow_opts);
        assert_eq!(policy.configured_sandbox, "read-only");
        assert_eq!(policy.configured_approval, "untrusted");
        assert!(!policy.image_generation);
        assert_eq!(
            policy.effective_sandbox_and_approval("bypass-permissions"),
            ("read-only", "untrusted")
        );

        let interactive_opts = SessionStartOptions {
            settings,
            strip_user_extra_args: false,
            ..SessionStartOptions::default()
        };
        let interactive = SessionPolicy::from_options(&interactive_opts);
        assert_eq!(interactive.configured_sandbox, "danger-full-access");
        assert_eq!(interactive.configured_approval, "never");
        assert!(interactive.image_generation);
        assert_eq!(
            interactive.effective_sandbox_and_approval("plan"),
            ("read-only", "untrusted")
        );
        // "Ask before edits" asks even when the settings would let Codex go on unasked.
        assert_eq!(
            interactive.effective_sandbox_and_approval("default"),
            ("read-only", "on-request")
        );
        assert_eq!(
            interactive.effective_sandbox_and_approval("accept-edits"),
            ("danger-full-access", "never")
        );
    }

    #[test]
    fn ask_mode_reads_freely_and_asks_before_edits_but_automations_keep_their_sandbox() {
        let chat = SessionPolicy::from_options(&SessionStartOptions::default());
        assert_eq!(
            chat.effective_sandbox_and_approval("default"),
            ("read-only", "on-request")
        );
        assert_eq!(
            chat.effective_sandbox_and_approval("accept-edits"),
            ("workspace-write", "on-request")
        );

        // A Worktree + Code step: Default, answered by the automation's checks.
        let flow = SessionPolicy::from_options(&SessionStartOptions {
            strip_user_extra_args: true,
            builtin_tools: Some(vec!["Edit".into()]),
            ..SessionStartOptions::default()
        });
        assert_eq!(
            flow.effective_sandbox_and_approval("default"),
            ("workspace-write", "on-request")
        );
    }
}
