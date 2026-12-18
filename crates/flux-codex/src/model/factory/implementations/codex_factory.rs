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
use flux_agent::mcp_bridge::McpBridgeServer;
use flux_agent::region::RouteKey;
use flux_agent::session::{SavedSession, Session};
use flux_agent::types::{
    AgentDescriptor, AgentIcon, AgentId, Capabilities, EffortOption, ModeOption, RateLimits,
    SessionCatalog, UserInput,
};
use futures::StreamExt;
use futures::channel::mpsc as async_mpsc;
use futures::executor::block_on;
use serde_json::{Value, json};

use crate::cli::{CodexCli, install_commands, proxy_env_pairs};
use crate::diff::history_file_diffs;
use crate::model::factory::{
    CodexConnection, CodexFactory, ConnectionState, SessionPolicy, apply_mode_to_translator,
    fetch_all_models, fetch_skills, handle_server_request, rpc_to_agent_error, run_handshake,
    run_initialize, spawn_limits_fetch,
};
use crate::private::{PrivateSession, sweep_leftovers_in, sweep_leftovers_once};
use crate::process::{AppServerProcess, ProcessEvent, SpawnOptions, lock, safe_cwd};
use crate::protocol::{
    ThreadConfigParams, account_read_params, codex_default_efforts, codex_default_modes,
    collect_efforts_from_models, default_auth_methods, filter_threads_for_cwd, parse_account,
    parse_rate_limits, parse_thread_list, parse_thread_metadata, rate_limits_read_params,
    sandbox_policy_json, thread_delete_params, thread_items_list_params, thread_list_params,
    thread_read_params, thread_start_params, thread_turns_list_params, turn_interrupt_params,
    turn_start_params,
};
use crate::translate::{CodexTranslator, history_turn_end};

/// Stable agent identifier for ChatGPT via Codex CLI.
pub const CHATGPT_AGENT_ID: &str = "chatgpt";

pub(in crate::model::factory) const RPC_TIMEOUT: Duration = Duration::from_secs(30);

const ASK_TIMEOUT: Duration = Duration::from_secs(60);

const MAX_HISTORY_PAGES: usize = 50;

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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hidden_sessions_are_supported_for_chats_and_private_steps() {
        let factory = CodexFactory::new();
        assert!(factory.supports_ephemeral_sessions());
        assert!(factory.supports_private_sessions());
    }
}
