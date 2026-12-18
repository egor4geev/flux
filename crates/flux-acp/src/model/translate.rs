//! Pure, I/O-light translator from ACP v1 frames to protocol-agnostic [`flux_agent::AgentEvent`]s.
//!
//! Handles streaming text and thinking, tool calls & full-file diffs (filtering out agent-private
//! artifact writes), task lists (`update_steps` and standard ACP `plan`), interactive permissions
//! (with auto-approval for read-only Flux MCP tools), interactive form elicitations (`ask_question`
//! single- and multi-select plus free-form Other), and `session/load` history replay.

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_agent::edits::EditProposal;
use flux_agent::mcp;
use flux_agent::{
    AgentEvent, Answer, ContextUsage, FileDiff, Pending, PendingKind, PermissionOption,
    PermissionOptionKind, Question, QuestionOption, TaskItem, TaskStatus, ToolCall, ToolResult,
    ToolState, TurnSummary,
};
use serde_json::{Map, Value, json};

use crate::model::protocol::{
    InitializeResult, ParsedConfig, PromptResult, SessionResult, mode_role_from_id,
    parse_available_commands, parse_permission_options, parse_session_config,
};

/// Metadata kept for an in-flight `session/request_permission` call so [`AcpTranslator::encode_answer`]
/// can map a Flux [`Answer`] back to the agent's JSON-RPC response.
#[derive(Debug, Clone)]
pub struct PendingPermission {
    pub rpc_id: Value,
    pub tool_use_id: String,
    pub options: Vec<PermissionOption>,
}

/// Metadata kept for one question field in an `elicitation/create` (`mode: "form"`) request.
#[derive(Debug, Clone)]
pub struct ElicitationField {
    pub key: String,
    pub other_key: Option<String>,
    pub title: String,
    pub multi_select: bool,
    /// `(wire_const, display_title)` pairs.
    pub options: Vec<(String, String)>,
}

/// Metadata kept for an in-flight `elicitation/create` call.
#[derive(Debug, Clone)]
pub struct PendingElicitation {
    pub rpc_id: Value,
    pub tool_use_id: String,
    pub fields: Vec<ElicitationField>,
}

/// Action the connection should take when a `session/request_permission` or `elicitation/create`
/// request arrives from the agent.
#[derive(Debug, Clone)]
pub enum RequestAction {
    /// Reply immediately to the agent without bothering the user (e.g. read-only Flux MCP tools).
    AutoRespond { rpc_id: Value, result: Value },
    /// Surface a [`Pending`] card to the user and wait for [`AgentConnection::answer`].
    EmitEvents(Vec<AgentEvent>),
}

/// Stateful translator for one ACP session.
#[derive(Debug, Default)]
pub struct AcpTranslator {
    /// Tool call IDs already emitted via `AgentEvent::ToolStart`.
    seen_tools: HashSet<String>,
    /// Unwrapped qualified MCP tool names (`mcp_flux_<tool>`, `mcp__<server>__<tool>`) remembered
    /// per `toolCallId` for lazy `call_mcp_tool` wrappers whose later updates may omit `rawInput`.
    unwrapped_mcp_names: HashMap<String, String>,
    /// Read-only Flux MCP tool names (bare names without `mcp_flux_` prefix) that should be
    /// auto-approved on `session/request_permission`.
    read_only_flux_tools: HashSet<String>,
    /// Full-autopilot bypass mode: auto-approve tool and edit permission requests without asking.
    bypass_permissions: bool,
    /// Active pending `session/request_permission` requests keyed by synthetic request ID.
    permissions: HashMap<String, PendingPermission>,
    /// Active pending `elicitation/create` requests keyed by synthetic request ID.
    elicitations: HashMap<String, PendingElicitation>,
    /// In-flight `session/prompt` request IDs (supports mid-turn steering where prompt #2 closes
    /// prompt #1 early without `usage`).
    active_prompts: Vec<(u64, Instant)>,
    /// Cached model list from `session/new|load|resume` so `config_option_update` preserves
    /// per-model effort matrices.
    last_config: ParsedConfig,
    /// Monotonic counter for synthetic request IDs when needed.
    next_req: u64,
}

impl AcpTranslator {
    pub fn new(read_only_flux_tools: HashSet<String>) -> Self {
        Self {
            read_only_flux_tools,
            ..Self::default()
        }
    }

    pub fn set_bypass_permissions(&mut self, on: bool) {
        self.bypass_permissions = on;
    }

    pub fn bypass_permissions(&self) -> bool {
        self.bypass_permissions
    }

    /// Translates `initialize` + `session/new|load|resume` into [`AgentEvent::Ready`].
    pub fn translate_ready(
        &mut self,
        init: &InitializeResult,
        session: &SessionResult,
    ) -> AgentEvent {
        self.last_config = session.config.clone();
        AgentEvent::Ready {
            session_id: (!session.session_id.is_empty()).then(|| session.session_id.clone()),
            version: init.agent_version.clone(),
            account: None,
            tier: session.tier.clone(),
            models: session.config.models.clone(),
            modes: session.config.modes.clone(),
            efforts: session.config.efforts.clone(),
            current_model: session.config.current_model.clone(),
            current_mode: session.config.current_mode.clone(),
            current_effort: session.config.current_effort.clone(),
            commands: Vec::new(),
        }
    }

    /// Records a newly sent `session/prompt` request ID.
    pub fn note_prompt_sent(&mut self, request_id: u64) {
        self.active_prompts.push((request_id, Instant::now()));
    }

    /// Forgets a prompt recorded before sending that never went out.
    pub fn forget_prompt(&mut self, request_id: u64) {
        self.active_prompts.retain(|(id, _)| *id != request_id);
    }

    pub fn has_active_prompts(&self) -> bool {
        !self.active_prompts.is_empty()
    }

    /// Translates the completion of a `session/prompt` request.
    ///
    /// When a second prompt steers an active turn (`PROTOCOL.md` §4.3), `agy` immediately resolves
    /// the first prompt with `stopReason: "end_turn"` and no `usage`, while streaming continues
    /// under the second prompt. Only when the **last** active prompt finishes do we emit
    /// [`AgentEvent::TurnFinished`] and [`AgentEvent::Idle`].
    pub fn translate_prompt_finished(
        &mut self,
        request_id: u64,
        result: Result<PromptResult, String>,
    ) -> Vec<AgentEvent> {
        let started = self
            .active_prompts
            .iter()
            .position(|(id, _)| *id == request_id)
            .map(|idx| self.active_prompts.remove(idx).1);

        // Another prompt is already in flight (mid-turn steering): keep streaming seamlessly.
        if !self.active_prompts.is_empty() {
            return Vec::new();
        }

        let duration = started
            .map(|since| since.elapsed())
            .unwrap_or(Duration::ZERO);
        let mut events = self.clear_pending_events(false);

        match result {
            Ok(done) => {
                if done.stop_reason == "cancelled" {
                    events.push(AgentEvent::Interrupted);
                    events.push(AgentEvent::Idle);
                } else {
                    let is_error = matches!(done.stop_reason.as_str(), "refusal");
                    let reason = (done.stop_reason != "end_turn").then_some(done.stop_reason);
                    events.push(AgentEvent::TurnFinished(TurnSummary {
                        duration,
                        cost_usd: 0.0,
                        is_error,
                        reason,
                        errors: Vec::new(),
                        new_lsp_errors: None,
                    }));
                    events.push(AgentEvent::Idle);
                }
            }
            Err(message) => {
                events.push(AgentEvent::TurnFinished(TurnSummary {
                    duration,
                    cost_usd: 0.0,
                    is_error: true,
                    reason: Some("error".into()),
                    errors: vec![message],
                    new_lsp_errors: None,
                }));
                events.push(AgentEvent::Idle);
            }
        }
        events
    }

    /// Clears pending permission/elicitation requests after client-initiated `session/cancel`.
    pub fn clear_pending_on_cancel(&mut self) -> Vec<AgentEvent> {
        self.clear_pending_events(true)
    }

    fn clear_pending_events(&mut self, interrupted: bool) -> Vec<AgentEvent> {
        let mut events = Vec::new();
        for (req_id, _) in self.permissions.drain() {
            events.push(AgentEvent::PendingResolved {
                request_id: req_id,
                interrupted,
            });
        }
        for (req_id, _) in self.elicitations.drain() {
            events.push(AgentEvent::PendingResolved {
                request_id: req_id,
                interrupted,
            });
        }
        events
    }

    /// Translates one `session/update` notification `params` into zero or more [`AgentEvent`]s.
    pub fn translate_update(&mut self, params: &Value) -> Vec<AgentEvent> {
        let update = &params["update"];
        let kind = update["sessionUpdate"].as_str().unwrap_or_default();
        match kind {
            "agent_message_chunk" => {
                let text = extract_text_content(&update["content"]);
                if text.is_empty() {
                    Vec::new()
                } else {
                    vec![AgentEvent::TextDelta(text)]
                }
            }
            "agent_thought_chunk" => {
                let text = extract_text_content(&update["content"]);
                if text.is_empty() {
                    Vec::new()
                } else {
                    vec![AgentEvent::ThinkingDelta { text, tokens: None }]
                }
            }
            "user_message_chunk" => {
                let text = extract_text_content(&update["content"]);
                if text.is_empty() {
                    Vec::new()
                } else {
                    vec![AgentEvent::UserReplay {
                        uuid: None,
                        text,
                        images: Vec::new(),
                        at: None,
                    }]
                }
            }
            "tool_call" | "tool_call_update" => self.translate_tool_update(update),
            "usage_update" => {
                let used = update["used"].as_u64().unwrap_or(0);
                let max = update["size"].as_u64().unwrap_or(0);
                if max > 0 {
                    vec![AgentEvent::ContextUpdated(ContextUsage { used, max })]
                } else {
                    Vec::new()
                }
            }
            "session_info_update" => {
                if let Some(title) = update["title"]
                    .as_str()
                    .map(str::trim)
                    .filter(|s| !s.is_empty())
                {
                    vec![AgentEvent::TitleUpdated(title.to_string())]
                } else {
                    Vec::new()
                }
            }
            "available_commands_update" => {
                vec![AgentEvent::CommandsUpdated(parse_available_commands(
                    update,
                ))]
            }
            "config_option_update" => {
                let parsed = parse_session_config(update);
                self.translate_config_delta(parsed)
            }
            "current_mode_update" => {
                if let Some(mode) = update["currentModeId"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string)
                {
                    self.last_config.current_mode = Some(mode.clone());
                    vec![AgentEvent::ConfigUpdated {
                        models: None,
                        modes: None,
                        efforts: None,
                        current_model: None,
                        current_mode: Some(mode),
                        current_effort: None,
                    }]
                } else {
                    Vec::new()
                }
            }
            "plan" => {
                // Standard ACP task list notification (`entries: [{ content, priority, status }]`).
                let tasks: Vec<TaskItem> = update["entries"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .enumerate()
                    .filter_map(|(idx, entry)| {
                        let subject = entry["content"].as_str()?.trim().to_string();
                        if subject.is_empty() {
                            return None;
                        }
                        let status =
                            TaskStatus::from_wire(entry["status"].as_str().unwrap_or("pending"));
                        Some(TaskItem {
                            id: format!("plan-{}", idx + 1),
                            subject,
                            active_form: None,
                            status,
                        })
                    })
                    .collect();
                if tasks.is_empty() {
                    Vec::new()
                } else {
                    vec![AgentEvent::TasksUpdated(tasks)]
                }
            }
            _ => Vec::new(),
        }
    }

    /// Translates `configOptions` returned by `session/set_config_option` or `config_option_update`.
    pub fn translate_config_options(&mut self, value: &Value) -> Vec<AgentEvent> {
        let parsed = parse_session_config(value);
        self.translate_config_delta(parsed)
    }

    fn translate_config_delta(&mut self, mut parsed: ParsedConfig) -> Vec<AgentEvent> {
        // Preserve local `bypass-permissions` mode against server config echoes.
        if self.bypass_permissions {
            parsed.current_mode = Some(crate::protocol::BYPASS_PERMISSIONS_MODE_ID.to_string());
        }
        // `config_option_update` does not repeat `models.availableModels`, so preserve per-model
        // effort lists from the initial `session/new` / `session/load` response when model IDs match.
        if !self.last_config.models.is_empty() && !parsed.models.is_empty() {
            for model in &mut parsed.models {
                if let Some(prev) = self.last_config.models.iter().find(|m| m.id == model.id)
                    && !prev.efforts.is_empty()
                {
                    model.efforts = prev.efforts.clone();
                }
            }
        }
        let models = (!parsed.models.is_empty()).then(|| parsed.models.clone());
        let modes = (!parsed.modes.is_empty()).then(|| parsed.modes.clone());
        let efforts = (!parsed.efforts.is_empty()).then(|| parsed.efforts.clone());
        if let Some(ref m) = models {
            self.last_config.models = m.clone();
        }
        if let Some(ref m) = modes {
            self.last_config.modes = m.clone();
        }
        if let Some(ref e) = efforts {
            self.last_config.efforts = e.clone();
        }
        if parsed.current_model.is_some() {
            self.last_config.current_model = parsed.current_model.clone();
        }
        if parsed.current_mode.is_some() {
            self.last_config.current_mode = parsed.current_mode.clone();
        }
        if parsed.current_effort.is_some() {
            self.last_config.current_effort = parsed.current_effort.clone();
        }
        vec![AgentEvent::ConfigUpdated {
            models,
            modes,
            efforts,
            current_model: parsed.current_model,
            current_mode: parsed.current_mode,
            current_effort: parsed.current_effort,
        }]
    }

    fn translate_tool_update(&mut self, update: &Value) -> Vec<AgentEvent> {
        let Some(tool_id) = update["toolCallId"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string)
        else {
            return Vec::new();
        };

        let (raw_name, input) = self.resolve_tool_call(update, Some(&tool_id));
        let start_input = if input.is_null() {
            json!({})
        } else {
            input.clone()
        };
        let status_str = update["status"].as_str().unwrap_or("in_progress");
        let state = map_tool_state(status_str);
        let artifact = is_artifact_write(&raw_name, &start_input, update);
        let call = classify_tool_call(&raw_name, update, &start_input, artifact);

        let mut events = Vec::new();

        // Extract `update_steps` into Flux's live task checklist (`Session::tasks`).
        if raw_name == "update_steps"
            && let Some(tasks) = parse_update_steps(&start_input)
        {
            events.push(AgentEvent::TasksUpdated(tasks));
        }

        let is_new = self.seen_tools.insert(tool_id.clone());
        if is_new {
            let label = activity_label_for(&call, &raw_name);
            events.push(AgentEvent::ToolStart {
                tool_use_id: tool_id.clone(),
                parent: None,
                name: raw_name.clone(),
                input: start_input,
                call: call.clone(),
                state,
                activity_label: Some(label),
            });
        }

        let result = extract_tool_result(update, state, artifact);
        if !is_new || result.is_some() {
            events.push(AgentEvent::ToolUpdate {
                tool_use_id: tool_id,
                state: Some(state),
                input: (!input.is_null()).then_some(input),
                call: Some(call),
                result,
                task: None,
            });
        }

        events
    }

    /// Translates an incoming `session/request_permission` JSON-RPC request.
    pub fn translate_permission(&mut self, rpc_id: Value, params: &Value) -> RequestAction {
        let tool_call = &params["toolCall"];
        let options = parse_permission_options(&params["options"]);
        let wire_tool_id = tool_call["toolCallId"].as_str().filter(|s| !s.is_empty());
        let (raw_name, resolved_input) = self.resolve_tool_call(tool_call, wire_tool_id);
        let input = if resolved_input.is_null() {
            json!({})
        } else {
            resolved_input
        };

        // Full autopilot (`Bypass permissions`): auto-approve tool/edit permission requests.
        if self.bypass_permissions
            && let Some(allow) = pick_allow_option(&options, false)
        {
            return RequestAction::AutoRespond {
                rpc_id,
                result: crate::protocol::permission_selected_response(&allow.option_id),
            };
        }

        // `agy acp` requests permission even for read-only MCP tools (`PROTOCOL.md` §7).
        // Auto-approve our own read-only `mcp_flux_*` tools transparently.
        if let Some(flux_name) = mcp::flux_tool(&raw_name)
            && self.read_only_flux_tools.contains(flux_name)
            && let Some(allow) = pick_allow_option(&options, false)
        {
            return RequestAction::AutoRespond {
                rpc_id,
                result: crate::protocol::permission_selected_response(&allow.option_id),
            };
        }

        let req_id = self.alloc_request_id(&rpc_id);
        let tool_use_id = wire_tool_id.unwrap_or(&req_id).to_string();
        let artifact = is_artifact_write(&raw_name, &input, tool_call);

        let mut events = Vec::new();
        if self.seen_tools.insert(tool_use_id.clone()) {
            let call = classify_tool_call(&raw_name, tool_call, &input, artifact);
            let label = activity_label_for(&call, &raw_name);
            events.push(AgentEvent::ToolStart {
                tool_use_id: tool_use_id.clone(),
                parent: None,
                name: raw_name.clone(),
                input: input.clone(),
                call,
                state: ToolState::Waiting,
                activity_label: Some(label),
            });
        }

        let kind = if !artifact {
            if let Some(proposal) = extract_permission_edit(tool_call, &raw_name, &input) {
                PendingKind::Edit(proposal)
            } else {
                PendingKind::Tool
            }
        } else {
            PendingKind::Tool
        };

        let display_name = permission_display_name(&raw_name, tool_call);
        let description = permission_description(&raw_name, &input, tool_call);
        let suppress_always_allow = !options
            .iter()
            .any(|opt| opt.kind == PermissionOptionKind::AllowAlways);

        self.permissions.insert(
            req_id.clone(),
            PendingPermission {
                rpc_id,
                tool_use_id: tool_use_id.clone(),
                options: options.clone(),
            },
        );

        events.push(AgentEvent::PendingRequest(Pending {
            id: req_id,
            tool_use_id,
            tool: raw_name,
            display_name,
            description,
            input,
            kind,
            suggestions: Vec::new(),
            permission_options: options,
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow,
            from_agent: false,
        }));

        RequestAction::EmitEvents(events)
    }

    /// Translates an incoming `elicitation/create` (`mode: "form"`) JSON-RPC request.
    pub fn translate_elicitation(&mut self, rpc_id: Value, params: &Value) -> RequestAction {
        let mode = params["mode"].as_str().unwrap_or("form");
        if mode != "form" {
            return RequestAction::AutoRespond {
                rpc_id,
                result: crate::protocol::elicitation_decline_response(),
            };
        }

        let (questions, fields) = parse_elicitation_form(&params["requestedSchema"]);
        if questions.is_empty() {
            return RequestAction::AutoRespond {
                rpc_id,
                result: crate::protocol::elicitation_decline_response(),
            };
        }

        let req_id = self.alloc_request_id(&rpc_id);
        let tool_use_id = params["toolCallId"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(&req_id)
            .to_string();

        self.elicitations.insert(
            req_id.clone(),
            PendingElicitation {
                rpc_id,
                tool_use_id: tool_use_id.clone(),
                fields,
            },
        );

        let pending = Pending {
            id: req_id,
            tool_use_id,
            tool: "ask_question".into(),
            display_name: "Question".into(),
            description: params["message"]
                .as_str()
                .filter(|s| !s.is_empty())
                .map(str::to_string),
            input: params["requestedSchema"].clone(),
            kind: PendingKind::Questions(questions),
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: true,
            from_agent: false,
        };

        RequestAction::EmitEvents(vec![AgentEvent::PendingRequest(pending)])
    }

    /// Maps a user [`Answer`] to `(json_rpc_id, response_result)` for a pending permission or
    /// elicitation request.
    pub fn encode_answer(&mut self, request_id: &str, answer: &Answer) -> Option<(Value, Value)> {
        if let Some(perm) = self.permissions.remove(request_id) {
            let result = match answer {
                Answer::ChooseOption { option_id } => {
                    crate::protocol::permission_selected_response(option_id)
                }
                Answer::Allow { remember } | Answer::Edit { remember, .. } => {
                    let prefer_always = !remember.is_empty();
                    match pick_allow_option(&perm.options, prefer_always) {
                        Some(opt) => crate::protocol::permission_selected_response(&opt.option_id),
                        None => crate::protocol::permission_cancelled_response(),
                    }
                }
                Answer::Deny { .. } => match pick_reject_option(&perm.options) {
                    Some(opt) => crate::protocol::permission_selected_response(&opt.option_id),
                    None => crate::protocol::permission_cancelled_response(),
                },
                _ => crate::protocol::permission_cancelled_response(),
            };
            return Some((perm.rpc_id, result));
        }

        if let Some(elic) = self.elicitations.remove(request_id) {
            let result = match answer {
                Answer::Answers(pairs) => {
                    let content = encode_elicitation_answers(&elic.fields, pairs);
                    crate::protocol::elicitation_accept_response(content)
                }
                _ => crate::protocol::elicitation_decline_response(),
            };
            return Some((elic.rpc_id, result));
        }

        None
    }

    /// Resolves `(tool_name, tool_input)` from an ACP `tool_call` / `tool_call_update` payload,
    /// unwrapping lazy MCP invocations (`call_mcp_tool` with `ServerName`/`ToolName`/`Arguments`,
    /// introduced in `agy acp 1.5.30`) into standard `mcp_<server>_<tool>` names and unwrapped
    /// arguments.
    fn resolve_tool_call(&mut self, update: &Value, tool_id: Option<&str>) -> (String, Value) {
        let raw_name = tool_name(update);
        let input = tool_input(update);
        if raw_name == "call_mcp_tool" {
            if let Some((qualified, args)) = unwrap_lazy_mcp(&input) {
                if let Some(id) = tool_id {
                    self.unwrapped_mcp_names
                        .insert(id.to_string(), qualified.clone());
                }
                return (qualified, args);
            }
            if let Some(prev) = tool_id.and_then(|id| self.unwrapped_mcp_names.get(id)) {
                return (prev.clone(), Value::Null);
            }
        }
        (raw_name, input)
    }

    fn alloc_request_id(&mut self, rpc_id: &Value) -> String {
        self.next_req += 1;
        match rpc_id {
            Value::String(s) => format!("acp-{}-{}", self.next_req, s),
            Value::Number(n) => format!("acp-{}-{}", self.next_req, n),
            _ => format!("acp-{}", self.next_req),
        }
    }
}

// --- Tool classification & diff extraction ---

fn unwrap_lazy_mcp(input: &Value) -> Option<(String, Value)> {
    let server = input["ServerName"]
        .as_str()
        .or_else(|| input["server_name"].as_str())
        .or_else(|| input["server"].as_str())
        .filter(|s| !s.is_empty())?;
    let tool = input["ToolName"]
        .as_str()
        .or_else(|| input["tool_name"].as_str())
        .or_else(|| input["tool"].as_str())
        .filter(|s| !s.is_empty())?;
    let qualified = if server == mcp::SERVER {
        mcp::acp_tool_name(tool)
    } else if server.contains('_') {
        format!("mcp__{server}__{tool}")
    } else {
        format!("mcp_{server}_{tool}")
    };
    let args = match input.get("Arguments").or_else(|| input.get("arguments")) {
        Some(Value::String(s)) => serde_json::from_str::<Value>(s).unwrap_or_else(|_| json!({})),
        Some(v) if !v.is_null() => v.clone(),
        _ => json!({}),
    };
    Some((qualified, args))
}

fn split_generic_mcp(name: &str) -> Option<(&str, &str)> {
    if let Some(rest) = name.strip_prefix("mcp__")
        && let Some((server, tool)) = rest.split_once("__")
        && !server.is_empty()
        && !tool.is_empty()
    {
        return Some((server, tool));
    }
    if let Some(rest) = name.strip_prefix("mcp_")
        && let Some((server, tool)) = rest.split_once('_')
        && !server.is_empty()
        && !tool.is_empty()
    {
        return Some((server, tool));
    }
    None
}

fn tool_name(update: &Value) -> String {
    if let Some(name) = update["name"].as_str().filter(|s| !s.is_empty()) {
        return name.to_string();
    }
    if let Some(kind) = update["kind"].as_str().filter(|s| !s.is_empty()) {
        return kind.to_string();
    }
    "tool".to_string()
}

fn tool_input(update: &Value) -> Value {
    if let Some(raw) = update.get("rawInput").filter(|v| !v.is_null()) {
        raw.clone()
    } else if let Some(args) = update.get("args").filter(|v| !v.is_null()) {
        args.clone()
    } else {
        json!({})
    }
}

fn map_tool_state(status: &str) -> ToolState {
    match status {
        "pending" => ToolState::Waiting,
        "completed" => ToolState::Done,
        "failed" | "error" => ToolState::Failed,
        "cancelled" | "interrupted" => ToolState::Interrupted,
        _ => ToolState::Running,
    }
}

/// Returns true when a `write_file` call targets an agent-private artifact (e.g. Antigravity's
/// `implementation_plan.md` inside `~/.gemini/antigravity-cli/brain/<id>/`) rather than a user
/// workspace file (`PROTOCOL.md` §5.2).
pub fn is_artifact_write(name: &str, input: &Value, update: &Value) -> bool {
    if !matches!(name, "write_file" | "edit_file" | "Write" | "Edit") {
        return false;
    }
    if input.get("ArtifactMetadata").is_some_and(|v| !v.is_null()) {
        return true;
    }
    if let Some(path) = extract_tool_path(input, update) {
        let normalized = path.to_string_lossy().replace('\\', "/");
        if normalized.contains("/.gemini/antigravity-cli/brain/") {
            return true;
        }
    }
    false
}

fn extract_tool_path(input: &Value, update: &Value) -> Option<PathBuf> {
    let from_input = input["Path"]
        .as_str()
        .or_else(|| input["path"].as_str())
        .or_else(|| input["file_path"].as_str())
        .or_else(|| input["TargetFile"].as_str())
        .filter(|s| !s.is_empty());
    if let Some(path) = from_input {
        return Some(PathBuf::from(path));
    }
    update["locations"]
        .as_array()
        .and_then(|arr| arr.first())
        .and_then(|loc| loc["path"].as_str())
        .filter(|s| !s.is_empty())
        .map(PathBuf::from)
}

fn classify_tool_call(name: &str, update: &Value, input: &Value, artifact: bool) -> ToolCall {
    if artifact {
        let title = extract_tool_path(input, update)
            .and_then(|p| p.file_name().map(|n| n.to_string_lossy().into_owned()))
            .map(|file| format!("Artifact {file}"))
            .unwrap_or_else(|| "Write artifact".to_string());
        return ToolCall::Other { title };
    }

    if let Some(flux_name) = mcp::flux_tool(name) {
        return ToolCall::Mcp {
            server: mcp::SERVER.to_string(),
            tool: flux_name.to_string(),
        };
    }

    // Generic `mcp__<server>__<tool>` or `mcp_<server>_<tool>` naming from ACP servers.
    if let Some((server, tool)) = split_generic_mcp(name) {
        return ToolCall::Mcp {
            server: server.to_string(),
            tool: tool.to_string(),
        };
    }

    let kind = update["kind"].as_str().unwrap_or_default();
    match (name, kind) {
        ("read_file" | "view_file" | "Read", _) | (_, "read") => ToolCall::Read {
            path: extract_tool_path(input, update).unwrap_or_default(),
            offset: input["StartLine"]
                .as_u64()
                .or_else(|| input["offset"].as_u64()),
            limit: input["EndLine"]
                .as_u64()
                .or_else(|| input["limit"].as_u64()),
        },
        ("edit_file" | "replace_file_content" | "multi_replace_file_content" | "Edit", _) => {
            ToolCall::Edit {
                path: extract_tool_path(input, update).unwrap_or_default(),
                old: input["Target"]
                    .as_str()
                    .or_else(|| input["old_string"].as_str())
                    .unwrap_or_default()
                    .to_string(),
                new: input["Replacement"]
                    .as_str()
                    .or_else(|| input["new_string"].as_str())
                    .unwrap_or_default()
                    .to_string(),
                replace_all: false,
            }
        }
        ("write_file" | "write_to_file" | "Write", _) => ToolCall::Write {
            path: extract_tool_path(input, update).unwrap_or_default(),
            content: input["Content"]
                .as_str()
                .or_else(|| input["content"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        (_, "edit") => ToolCall::Edit {
            path: extract_tool_path(input, update).unwrap_or_default(),
            old: String::new(),
            new: String::new(),
            replace_all: false,
        },
        ("run_command" | "Bash" | "bash", _) | (_, "execute") => ToolCall::Command {
            command: input["CommandLine"]
                .as_str()
                .or_else(|| input["command"].as_str())
                .or_else(|| update["title"].as_str())
                .unwrap_or_default()
                .to_string(),
            description: input["toolSummary"]
                .as_str()
                .or_else(|| input["description"].as_str())
                .map(str::to_string),
            background: input["IsDaemon"].as_bool().unwrap_or(false),
        },
        ("grep_search" | "Grep" | "ripgrep", _) | (_, "search") => {
            if let Some(query) = input["query"].as_str().filter(|_| name == "search_web") {
                ToolCall::WebSearch {
                    query: query.to_string(),
                }
            } else {
                ToolCall::Search {
                    pattern: input["Query"]
                        .as_str()
                        .or_else(|| input["pattern"].as_str())
                        .or_else(|| input["query"].as_str())
                        .unwrap_or_default()
                        .to_string(),
                    path: input["SearchPath"]
                        .as_str()
                        .or_else(|| input["path"].as_str())
                        .map(str::to_string),
                }
            }
        }
        ("find_by_name" | "glob" | "Glob", _) => ToolCall::Glob {
            pattern: input["Pattern"]
                .as_str()
                .or_else(|| input["pattern"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        ("search_web" | "WebSearch", _) => ToolCall::WebSearch {
            query: input["query"]
                .as_str()
                .or_else(|| input["Query"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        ("read_url_content" | "WebFetch", _) | (_, "fetch") => ToolCall::WebFetch {
            url: input["Url"]
                .as_str()
                .or_else(|| input["url"].as_str())
                .unwrap_or_default()
                .to_string(),
        },
        ("invoke_subagent", _) => ToolCall::Subagent {
            description: input["Role"]
                .as_str()
                .or_else(|| input["TypeName"].as_str())
                .unwrap_or("Subagent")
                .to_string(),
            subagent_type: input["TypeName"].as_str().map(str::to_string),
            prompt: input["Prompt"].as_str().unwrap_or_default().to_string(),
            background: false,
        },
        ("update_steps", _) => ToolCall::TodoWrite {
            todos: parse_update_steps(input).unwrap_or_default(),
        },
        ("ask_question", _) => ToolCall::AskUserQuestion {
            questions: parse_ask_question_input(input),
        },
        _ => {
            let title = update["title"]
                .as_str()
                .filter(|s| !s.is_empty())
                .unwrap_or(name)
                .to_string();
            ToolCall::Other { title }
        }
    }
}

fn activity_label_for(call: &ToolCall, raw_name: &str) -> String {
    match call {
        ToolCall::Read { path, .. } => format!("Reading {}", short_name(path)),
        ToolCall::Edit { path, .. } | ToolCall::Write { path, .. } => {
            format!("Editing {}", short_name(path))
        }
        ToolCall::Command { description, .. } => description
            .clone()
            .unwrap_or_else(|| "Running command".to_string()),
        ToolCall::Search { .. } | ToolCall::Glob { .. } => "Searching".to_string(),
        ToolCall::WebFetch { .. } | ToolCall::WebSearch { .. } => "Searching web".to_string(),
        ToolCall::Subagent { description, .. } => description.clone(),
        ToolCall::Mcp { tool, .. } => format!("Running {tool}"),
        ToolCall::Other { title } => title.clone(),
        _ => raw_name.to_string(),
    }
}

fn short_name(path: &Path) -> String {
    path.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| path.to_string_lossy().into_owned())
}

fn extract_tool_result(update: &Value, state: ToolState, artifact: bool) -> Option<ToolResult> {
    if !matches!(
        state,
        ToolState::Done | ToolState::Failed | ToolState::Denied
    ) {
        return None;
    }

    let mut texts = Vec::new();
    let mut diffs = Vec::new();
    for item in update["content"].as_array().into_iter().flatten() {
        match item["type"].as_str().unwrap_or_default() {
            "content" => {
                let text = extract_text_content(&item["content"]);
                if !text.is_empty() {
                    texts.push(text);
                }
            }
            "text" => {
                if let Some(text) = item["text"].as_str().filter(|s| !s.is_empty()) {
                    texts.push(text.to_string());
                }
            }
            "diff" if !artifact && state == ToolState::Done => {
                if let Some(path) = item["path"].as_str().filter(|s| !s.is_empty()) {
                    let old_text = item["oldText"].as_str().map(str::to_string);
                    let new_text = item["newText"].as_str().unwrap_or_default().to_string();
                    diffs.push(FileDiff {
                        path: PathBuf::from(path),
                        old_text,
                        new_text,
                    });
                }
            }
            _ => {}
        }
    }

    let raw_output = update.get("rawOutput").filter(|v| !v.is_null());
    if texts.is_empty()
        && let Some(raw) = raw_output
    {
        if let Some(s) = raw.as_str().filter(|s| !s.is_empty()) {
            texts.push(s.to_string());
        } else if let Some(s) = raw["output"].as_str().filter(|s| !s.is_empty()) {
            texts.push(s.to_string());
        }
    }

    Some(ToolResult {
        text: texts.join("\n"),
        is_error: matches!(state, ToolState::Failed | ToolState::Denied),
        images: Vec::new(),
        diffs,
        structured: raw_output.and_then(flux_agent::session::slim_tool_result),
    })
}

fn extract_permission_edit(
    tool_call: &Value,
    raw_name: &str,
    input: &Value,
) -> Option<EditProposal> {
    // Prefer ACP's `content: [{ type: "diff", path, oldText?, newText }]` block.
    for item in tool_call["content"].as_array().into_iter().flatten() {
        if item["type"].as_str() == Some("diff")
            && let Some(path) = item["path"].as_str().filter(|s| !s.is_empty())
        {
            let old_text = item["oldText"].as_str();
            let new_text = item["newText"].as_str().unwrap_or_default();
            return Some(EditProposal::from_acp_diff(
                PathBuf::from(path),
                old_text,
                new_text,
            ));
        }
    }
    // Fallback to rawInput fields when a server omits the `content` diff block.
    if flux_agent::edits::is_edit_tool(raw_name)
        && let Some(path) = extract_tool_path(input, tool_call)
    {
        if let Some(content) = input["Content"]
            .as_str()
            .or_else(|| input["content"].as_str())
        {
            return Some(EditProposal::from_acp_diff(path, None, content));
        }
        if let (Some(target), Some(replacement)) = (
            input["Target"]
                .as_str()
                .or_else(|| input["old_string"].as_str()),
            input["Replacement"]
                .as_str()
                .or_else(|| input["new_string"].as_str()),
        ) {
            return Some(EditProposal::from_acp_diff(path, Some(target), replacement));
        }
    }
    None
}

fn permission_display_name(raw_name: &str, tool_call: &Value) -> String {
    if let Some(flux_name) = mcp::flux_tool(raw_name) {
        return format!("flux: {flux_name}");
    }
    if let Some((server, tool)) = split_generic_mcp(raw_name) {
        return format!("{server}: {tool}");
    }
    match raw_name {
        "run_command" => "Command".to_string(),
        "edit_file" => "Edit".to_string(),
        "write_file" => "Write".to_string(),
        other => tool_call["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(other)
            .to_string(),
    }
}

fn permission_description(raw_name: &str, input: &Value, tool_call: &Value) -> Option<String> {
    if raw_name == "run_command" {
        return input["CommandLine"]
            .as_str()
            .or_else(|| input["command"].as_str())
            .or_else(|| tool_call["title"].as_str())
            .map(str::to_string);
    }
    if let Some(summary) = input["toolSummary"].as_str().filter(|s| !s.is_empty()) {
        return Some(summary.to_string());
    }
    extract_tool_path(input, tool_call).map(|p| p.to_string_lossy().into_owned())
}

fn parse_update_steps(input: &Value) -> Option<Vec<TaskItem>> {
    let steps = input["steps"].as_array()?;
    let items: Vec<TaskItem> = steps
        .iter()
        .enumerate()
        .filter_map(|(idx, step)| {
            let subject = step["title"].as_str()?.trim().to_string();
            if subject.is_empty() {
                return None;
            }
            let status = TaskStatus::from_wire(step["status"].as_str().unwrap_or("pending"));
            Some(TaskItem {
                id: format!("step-{}", idx + 1),
                subject,
                active_form: None,
                status,
            })
        })
        .collect();
    Some(items)
}

fn parse_ask_question_input(input: &Value) -> Vec<Question> {
    input["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| {
            let question = item["question"].as_str()?.to_string();
            let multi_select = item["is_multi_select"].as_bool().unwrap_or(false);
            let options = item["options"]
                .as_array()
                .into_iter()
                .flatten()
                .enumerate()
                .filter_map(|(idx, opt)| {
                    let label = opt.as_str()?.to_string();
                    Some(QuestionOption {
                        value: (idx + 1).to_string(),
                        label,
                        description: String::new(),
                        preview: None,
                    })
                })
                .collect();
            Some(Question {
                question,
                header: String::new(),
                options,
                multi_select,
            })
        })
        .collect()
}

// --- Elicitation form parsing & answer encoding ---

fn parse_elicitation_form(schema: &Value) -> (Vec<Question>, Vec<ElicitationField>) {
    let Some(props) = schema["properties"].as_object() else {
        return (Vec::new(), Vec::new());
    };

    // Sort primary question keys (`q1`, `q2`, ...) naturally by numeric suffix so multi-question
    // forms keep their declared order even though JSON object keys are ordered lexicographically.
    let mut keys: Vec<&String> = props
        .keys()
        .filter(|key| !key.ends_with("_other"))
        .collect();
    keys.sort_by_key(|key| {
        let num = key
            .strip_prefix('q')
            .and_then(|rest| rest.parse::<u32>().ok())
            .unwrap_or(u32::MAX);
        (num, key.as_str())
    });

    let mut questions = Vec::new();
    let mut fields = Vec::new();
    for key in keys {
        let prop = &props[key];
        let title = prop["title"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or(key)
            .to_string();
        let other_key = format!("{key}_other");
        let has_other = props.contains_key(&other_key);

        let is_array = prop["type"].as_str() == Some("array");
        let raw_choices = if is_array {
            prop["items"]["anyOf"]
                .as_array()
                .or_else(|| prop["items"]["oneOf"].as_array())
        } else {
            prop["oneOf"]
                .as_array()
                .or_else(|| prop["anyOf"].as_array())
        };

        let mut options = Vec::new();
        let mut wire_options = Vec::new();
        for choice in raw_choices.into_iter().flatten() {
            let val = choice["const"]
                .as_str()
                .or_else(|| choice["title"].as_str())
                .unwrap_or_default()
                .to_string();
            let label = choice["title"].as_str().unwrap_or(&val).to_string();
            let description = choice["description"]
                .as_str()
                .unwrap_or_default()
                .to_string();
            if !val.is_empty() || !label.is_empty() {
                wire_options.push((val.clone(), label.clone()));
                options.push(QuestionOption {
                    value: val,
                    label,
                    description,
                    preview: None,
                });
            }
        }

        // Fallback for simple `enum` arrays.
        if options.is_empty()
            && let Some(enums) = prop["enum"].as_array()
        {
            for item in enums {
                if let Some(val) = item.as_str() {
                    wire_options.push((val.to_string(), val.to_string()));
                    options.push(QuestionOption {
                        value: val.to_string(),
                        label: val.to_string(),
                        description: String::new(),
                        preview: None,
                    });
                }
            }
        }

        questions.push(Question {
            question: title.clone(),
            header: String::new(),
            options,
            multi_select: is_array,
        });
        fields.push(ElicitationField {
            key: key.clone(),
            other_key: has_other.then_some(other_key),
            title,
            multi_select: is_array,
            options: wire_options,
        });
    }

    (questions, fields)
}

fn encode_elicitation_answers(fields: &[ElicitationField], answers: &[(String, String)]) -> Value {
    let mut map = Map::new();
    for (idx, field) in fields.iter().enumerate() {
        let answer_text = answers
            .iter()
            .find(|(q, _)| q == &field.title)
            .or_else(|| answers.get(idx))
            .map(|(_, a)| a.trim())
            .unwrap_or_default();
        if answer_text.is_empty() {
            continue;
        }
        if field.multi_select {
            let mut selected_consts = Vec::new();
            let mut unmatched = Vec::new();
            for part in split_multi_answer(answer_text, &field.options) {
                if let Some((wire, _)) = find_option(&field.options, &part) {
                    if !selected_consts.contains(&wire) {
                        selected_consts.push(wire);
                    }
                } else if !part.is_empty() {
                    unmatched.push(part);
                }
            }
            if !selected_consts.is_empty() {
                map.insert(field.key.clone(), json!(selected_consts));
            }
            if !unmatched.is_empty()
                && let Some(other_key) = &field.other_key
            {
                map.insert(other_key.clone(), json!(unmatched.join(", ")));
            }
        } else if let Some((wire, _)) = find_option(&field.options, answer_text) {
            map.insert(field.key.clone(), json!(wire));
        } else if let Some(other_key) = &field.other_key {
            map.insert(other_key.clone(), json!(answer_text));
        } else {
            map.insert(field.key.clone(), json!(answer_text));
        }
    }
    Value::Object(map)
}

fn find_option(options: &[(String, String)], text: &str) -> Option<(String, String)> {
    options
        .iter()
        .find(|(wire, label)| label == text || wire == text)
        .cloned()
}

/// Splits a comma-joined multi-select answer (`"Cheese, Olives, Extra mushrooms"`) while keeping
/// option labels that themselves contain commas intact.
fn split_multi_answer(text: &str, options: &[(String, String)]) -> Vec<String> {
    let mut remaining = text.trim();
    let mut parts = Vec::new();
    while !remaining.is_empty() {
        // Prefer matching a known option label at the start of `remaining`.
        let matched = options
            .iter()
            .filter_map(|(_, label)| {
                let after = remaining.strip_prefix(label.as_str())?;
                if after.is_empty() || after.starts_with(", ") {
                    Some((
                        label.len(),
                        label.as_str(),
                        after.strip_prefix(", ").unwrap_or(""),
                    ))
                } else {
                    None
                }
            })
            .max_by_key(|(len, _, _)| *len);
        if let Some((_, label, rest)) = matched {
            parts.push(label.to_string());
            remaining = rest.trim_start();
            continue;
        }
        match remaining.split_once(", ") {
            Some((head, rest)) => {
                parts.push(head.trim().to_string());
                remaining = rest.trim_start();
            }
            None => {
                parts.push(remaining.to_string());
                break;
            }
        }
    }
    parts
}

fn extract_text_content(content: &Value) -> String {
    if let Some(s) = content.as_str() {
        return s.to_string();
    }
    if content["type"].as_str() == Some("text") {
        return content["text"].as_str().unwrap_or_default().to_string();
    }
    String::new()
}

fn pick_allow_option(
    options: &[PermissionOption],
    prefer_always: bool,
) -> Option<&PermissionOption> {
    if prefer_always {
        options
            .iter()
            .find(|opt| opt.kind == PermissionOptionKind::AllowAlways)
            .or_else(|| {
                options
                    .iter()
                    .find(|opt| opt.kind == PermissionOptionKind::AllowOnce)
            })
    } else {
        options
            .iter()
            .find(|opt| opt.kind == PermissionOptionKind::AllowOnce)
            .or_else(|| {
                options
                    .iter()
                    .find(|opt| opt.kind == PermissionOptionKind::AllowAlways)
            })
    }
}

fn pick_reject_option(options: &[PermissionOption]) -> Option<&PermissionOption> {
    options
        .iter()
        .find(|opt| opt.kind == PermissionOptionKind::RejectOnce)
        .or_else(|| {
            options
                .iter()
                .find(|opt| opt.kind == PermissionOptionKind::RejectAlways)
        })
}

/// Checks whether a mode ID corresponds to a known semantic role.
#[allow(dead_code)]
fn _mode_role_used(id: &str) -> flux_agent::ModeRole {
    mode_role_from_id(id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::protocol::{parse_initialize, parse_prompt_result, parse_session_result};
    use flux_agent::{EntryKind, Session, Status};

    /// Replays a recorded `tests/fixtures/*.jsonl` transcript through [`AcpTranslator`] and
    /// [`Session`].
    fn replay_fixture(jsonl: &str, read_only_flux: &[&str]) -> (Session, Vec<Pending>, usize) {
        let mut session = Session::new("gemini".into(), PathBuf::from("/tmp/project"));
        let mut translator =
            AcpTranslator::new(read_only_flux.iter().map(|s| (*s).to_string()).collect());
        let mut init = InitializeResult::default();
        let mut seen_pending = Vec::new();
        let mut auto_approved = 0;

        for line in jsonl.lines() {
            let line = line.trim();
            if line.is_empty() {
                continue;
            }
            let record: Value = serde_json::from_str(line).unwrap();
            let dir = record["dir"].as_str().unwrap_or_default();
            let msg = &record["msg"];
            if dir == "out" {
                match msg["method"].as_str().unwrap_or_default() {
                    "session/prompt" => {
                        if let Some(id) = msg["id"].as_u64() {
                            translator.note_prompt_sent(id);
                        }
                    }
                    "session/cancel" => {
                        for ev in translator.clear_pending_on_cancel() {
                            session.apply_event(ev);
                        }
                    }
                    _ => {}
                }
                continue;
            }
            if let Some(method) = msg["method"].as_str() {
                match method {
                    "session/update" => {
                        for ev in translator.translate_update(&msg["params"]) {
                            session.apply_event(ev);
                        }
                    }
                    "session/request_permission" => {
                        match translator.translate_permission(msg["id"].clone(), &msg["params"]) {
                            RequestAction::AutoRespond { .. } => auto_approved += 1,
                            RequestAction::EmitEvents(evs) => {
                                for ev in evs {
                                    if let AgentEvent::PendingRequest(ref p) = ev {
                                        seen_pending.push(p.clone());
                                    }
                                    session.apply_event(ev);
                                }
                            }
                        }
                    }
                    "elicitation/create" => {
                        if let RequestAction::EmitEvents(evs) =
                            translator.translate_elicitation(msg["id"].clone(), &msg["params"])
                        {
                            for ev in evs {
                                if let AgentEvent::PendingRequest(ref p) = ev {
                                    seen_pending.push(p.clone());
                                }
                                session.apply_event(ev);
                            }
                        }
                    }
                    _ => {}
                }
            } else if let Some(result) = msg.get("result") {
                if result.get("agentInfo").is_some() {
                    init = parse_initialize(result);
                } else if result.get("sessionId").is_some() {
                    let parsed = parse_session_result(result);
                    let ready = translator.translate_ready(&init, &parsed);
                    session.apply_event(ready);
                } else if result.get("stopReason").is_some()
                    && let Some(id) = msg["id"].as_u64()
                {
                    let done = parse_prompt_result(result);
                    for ev in translator.translate_prompt_finished(id, Ok(done)) {
                        session.apply_event(ev);
                    }
                }
            }
        }
        (session, seen_pending, auto_approved)
    }

    #[test]
    fn replays_01_init_basic_fixture() {
        let fixture = include_str!("../../tests/fixtures/01_init_basic.jsonl");
        let (session, _, _) = replay_fixture(fixture, &[]);
        assert!(session.info.session_id.is_some());
        assert_eq!(session.info.version.as_deref(), Some("1.5.20"));
        assert_eq!(session.info.tier.as_deref(), Some("Google AI Pro"));
        assert!(!session.models.is_empty());
        assert_eq!(session.info.available_modes.len(), 5);
        assert!(
            session
                .info
                .available_modes
                .iter()
                .any(|m| m.role == flux_agent::ModeRole::BypassPermissions)
        );
        assert_eq!(session.commands.len(), 13);
        assert!(session.context.is_some());
        assert_eq!(session.info.title.as_deref(), Some("Hello From Hydrogen"));
    }

    #[test]
    fn replays_02a_edits_and_preserves_full_diffs_for_rollback() {
        let fixture = include_str!("../../tests/fixtures/02a_edits_with_caps.jsonl");
        let (session, seen_pending, _) = replay_fixture(fixture, &[]);
        assert_eq!(seen_pending.len(), 4);
        assert!(matches!(seen_pending[0].kind, PendingKind::Edit(_)));
        assert!(matches!(seen_pending[1].kind, PendingKind::Tool));
        assert!(matches!(seen_pending[2].kind, PendingKind::Edit(_)));
        // Both created.txt and hello.txt must be tracked in changed_files with full original text!
        let created = session
            .changed_file(Path::new("/tmp/projectskf0uk/created.txt"))
            .expect("created.txt tracked");
        assert_eq!(created.original, None);
        let edited = session
            .changed_file(Path::new("/tmp/projectskf0uk/hello.txt"))
            .expect("hello.txt tracked");
        assert_eq!(edited.original.as_deref(), Some("line 1\nline 2\nline 3\n"));
        // Turn restores should also see both files.
        let turn_end = session
            .entries
            .iter()
            .find(|e| matches!(e.kind, EntryKind::TurnEnd(_)))
            .expect("turn end")
            .id;
        let restores = session.turn_restores(turn_end);
        assert_eq!(restores.len(), 2);
    }

    #[test]
    fn replays_03_thinking_questions_tasks_and_excludes_artifacts() {
        let fixture = include_str!("../../tests/fixtures/03_thinking_questions_plan.jsonl");
        let (session, seen_pending, _) = replay_fixture(fixture, &[]);
        // Thinking entries present.
        assert!(
            session
                .entries
                .iter()
                .any(|e| matches!(e.kind, EntryKind::Thinking { .. }))
        );
        // Tasks updated by `update_steps`.
        assert_eq!(session.tasks.len(), 3);
        assert!(
            session
                .tasks
                .iter()
                .all(|t| t.status == TaskStatus::Completed)
        );
        // Question card extracted from `elicitation/create`.
        let q = seen_pending
            .iter()
            .find(|p| matches!(p.kind, PendingKind::Questions(_)))
            .expect("question card");
        let PendingKind::Questions(qs) = &q.kind else {
            unreachable!()
        };
        assert_eq!(qs.len(), 1);
        assert_eq!(qs[0].question, "Which color?");
        assert!(!qs[0].multi_select);
        assert_eq!(qs[0].options.len(), 2);
        // Plan mode active.
        assert_eq!(session.info.mode, "plan");
        // Artifact `implementation_plan.md` MUST NOT appear in workspace changed_files!
        assert!(session.changed_files.is_empty());
    }

    #[test]
    fn replays_04_cancel_and_mid_turn_steer() {
        let fixture = include_str!("../../tests/fixtures/04_cancel_and_steer.jsonl");
        let (session, _, _) = replay_fixture(fixture, &[]);
        // Cancel produced an Interrupted notice.
        assert!(
            session
                .entries
                .iter()
                .any(|e| matches!(e.kind, EntryKind::Notice(flux_agent::Notice::Interrupted)))
        );
        // Mid-turn steering kept streaming and produced exactly ONE TurnEnd for the combined steered run.
        let turn_ends: Vec<_> = session
            .entries
            .iter()
            .filter(|e| matches!(e.kind, EntryKind::TurnEnd(_)))
            .collect();
        assert_eq!(turn_ends.len(), 1);
        assert_eq!(session.status, Status::Idle);
        let full_text: String = session
            .entries
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert!(full_text.contains("STEERED"));
    }

    #[test]
    fn replays_05_subagent_and_multiselect_question() {
        let fixture = include_str!("../../tests/fixtures/05_subagent_image_multiselect.jsonl");
        let (session, seen_pending, _) = replay_fixture(fixture, &[]);
        assert!(session.entries.iter().any(|e| matches!(
            &e.kind,
            EntryKind::Tool(t) if matches!(t.call, ToolCall::Subagent { .. })
        )));
        let q = seen_pending
            .iter()
            .find(|p| matches!(p.kind, PendingKind::Questions(_)))
            .expect("multiselect question");
        let PendingKind::Questions(qs) = &q.kind else {
            unreachable!()
        };
        assert!(qs[0].multi_select);
        assert_eq!(qs[0].options[0].label, "Cheese");
        assert_eq!(qs[0].options[1].label, "Olives");
    }

    #[test]
    fn replays_06_mcp_auto_approves_read_only_flux_tool() {
        let fixture = include_str!("../../tests/fixtures/06_mcp_server.jsonl");
        let (session, seen_pending, auto_approved) = replay_fixture(fixture, &["get_greeting"]);
        // `mcp_flux_get_greeting` is read-only -> auto-approved; `mcp_flux_write_note` -> card.
        assert_eq!(auto_approved, 1);
        assert_eq!(seen_pending.len(), 1);
        assert_eq!(seen_pending[0].tool, "mcp_flux_write_note");
        assert!(session.entries.iter().any(|e| matches!(
            &e.kind,
            EntryKind::Tool(t) if matches!(&t.call, ToolCall::Mcp { server, tool } if server == "flux" && tool == "get_greeting")
        )));
    }

    #[test]
    fn encodes_single_multi_and_other_elicitation_answers() {
        let mut tr = AcpTranslator::default();
        let params = json!({
            "toolCallId": "call_1",
            "mode": "form",
            "requestedSchema": {
                "type": "object",
                "properties": {
                    "q1": {
                        "type": "string",
                        "title": "Color?",
                        "oneOf": [
                            { "const": "1", "title": "Red" },
                            { "const": "2", "title": "Blue" }
                        ]
                    },
                    "q1_other": { "type": "string", "title": "Other" },
                    "q2": {
                        "type": "array",
                        "title": "Toppings?",
                        "items": {
                            "anyOf": [
                                { "const": "1", "title": "Cheese" },
                                { "const": "2", "title": "Olives" }
                            ]
                        }
                    },
                    "q2_other": { "type": "string", "title": "Other" }
                }
            }
        });
        let RequestAction::EmitEvents(evs) = tr.translate_elicitation(json!("1"), &params) else {
            panic!("expected EmitEvents");
        };
        let AgentEvent::PendingRequest(pending) = &evs[0] else {
            panic!("expected PendingRequest");
        };
        let (rpc_id, response) = tr
            .encode_answer(
                &pending.id,
                &Answer::Answers(vec![
                    ("Color?".into(), "Green".into()),
                    ("Toppings?".into(), "Cheese, Olives, Extra basil".into()),
                ]),
            )
            .expect("encoded answer");
        assert_eq!(rpc_id, json!("1"));
        assert_eq!(
            response,
            json!({
                "action": "accept",
                "content": {
                    "q1_other": "Green",
                    "q2": ["1", "2"],
                    "q2_other": "Extra basil",
                }
            })
        );
    }

    #[test]
    fn unwraps_lazy_call_mcp_tool_for_flux_read_only_and_write() {
        let mut tr = AcpTranslator::new(["fluxgram_chats".to_string()].into_iter().collect());

        // `agy acp 1.5.30` wraps lazy MCP calls in `call_mcp_tool` with `kind: "execute"`.
        let ro_call = json!({
            "sessionUpdate": "tool_call",
            "toolCallId": "call_ro_1",
            "name": "call_mcp_tool",
            "kind": "execute",
            "status": "pending",
            "title": "MCP Tool fluxgram_chats",
            "rawInput": {
                "ServerName": "flux",
                "ToolName": "fluxgram_chats",
                "Arguments": { "limit": 20 }
            }
        });
        let start_events = tr.translate_update(&json!({ "update": ro_call }));
        assert!(start_events.iter().any(|ev| matches!(
            ev,
            AgentEvent::ToolStart {
                name,
                input,
                call: ToolCall::Mcp { server, tool },
                ..
            } if name == "mcp_flux_fluxgram_chats"
                && server == "flux"
                && tool == "fluxgram_chats"
                && input == &json!({ "limit": 20 })
        )));

        // Read-only Flux MCP tool wrapped in `call_mcp_tool` must be auto-approved.
        let ro_perm = json!({
            "toolCall": ro_call,
            "options": [
                { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                { "optionId": "deny", "name": "Deny", "kind": "reject_once" }
            ]
        });
        assert!(matches!(
            tr.translate_permission(json!("1"), &ro_perm),
            RequestAction::AutoRespond { .. }
        ));

        // Follow-up completion update omitting `rawInput` stays `ToolCall::Mcp` and keeps input.
        let ro_done = json!({
            "sessionUpdate": "tool_call_update",
            "toolCallId": "call_ro_1",
            "name": "call_mcp_tool",
            "kind": "execute",
            "status": "completed",
            "title": "MCP Tool fluxgram_chats",
            "content": [{ "type": "text", "text": "[]" }]
        });
        let done_events = tr.translate_update(&json!({ "update": ro_done }));
        assert!(done_events.iter().any(|ev| matches!(
            ev,
            AgentEvent::ToolUpdate {
                call: Some(ToolCall::Mcp { server, tool }),
                input: None,
                state: Some(ToolState::Done),
                ..
            } if server == "flux" && tool == "fluxgram_chats"
        )));

        // Non-read-only Flux MCP tool wrapped in `call_mcp_tool` surfaces unwrapped `Pending`.
        let write_perm = json!({
            "toolCall": {
                "sessionUpdate": "tool_call",
                "toolCallId": "call_w_1",
                "name": "call_mcp_tool",
                "kind": "execute",
                "status": "pending",
                "title": "MCP Tool fluxgram_send_message",
                "rawInput": {
                    "ServerName": "flux",
                    "ToolName": "fluxgram_send_message",
                    "Arguments": { "chat_id": "42", "text": "hello" }
                }
            },
            "options": [
                { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                { "optionId": "deny", "name": "Deny", "kind": "reject_once" }
            ]
        });
        let RequestAction::EmitEvents(evs) = tr.translate_permission(json!("2"), &write_perm)
        else {
            panic!("expected EmitEvents for write Flux MCP tool");
        };
        let pending = evs
            .iter()
            .find_map(|e| match e {
                AgentEvent::PendingRequest(p) => Some(p),
                _ => None,
            })
            .expect("PendingRequest");
        assert_eq!(pending.tool, "mcp_flux_fluxgram_send_message");
        assert_eq!(pending.display_name, "flux: fluxgram_send_message");
        assert_eq!(pending.input, json!({ "chat_id": "42", "text": "hello" }));
    }

    #[test]
    fn unwraps_lazy_call_mcp_tool_for_third_party_server() {
        let mut tr = AcpTranslator::new(["query".to_string()].into_iter().collect());
        let perm = json!({
            "toolCall": {
                "sessionUpdate": "tool_call",
                "toolCallId": "call_ext_1",
                "name": "call_mcp_tool",
                "kind": "execute",
                "status": "pending",
                "title": "MCP Tool query",
                "rawInput": {
                    "ServerName": "my_db",
                    "ToolName": "query",
                    "Arguments": { "sql": "SELECT 1" }
                }
            },
            "options": [
                { "optionId": "allow", "name": "Allow", "kind": "allow_once" },
                { "optionId": "deny", "name": "Deny", "kind": "reject_once" }
            ]
        });
        // Even though "query" is in `read_only_flux_tools`, server is NOT `flux` -> never auto-approved.
        let RequestAction::EmitEvents(evs) = tr.translate_permission(json!("3"), &perm) else {
            panic!("third-party MCP tool must not be auto-approved");
        };
        assert!(evs.iter().any(|ev| matches!(
            ev,
            AgentEvent::ToolStart {
                call: ToolCall::Mcp { server, tool },
                ..
            } if server == "my_db" && tool == "query"
        )));
        let pending = evs
            .iter()
            .find_map(|e| match e {
                AgentEvent::PendingRequest(p) => Some(p),
                _ => None,
            })
            .expect("PendingRequest");
        assert_eq!(pending.display_name, "my_db: query");
        assert_eq!(pending.input, json!({ "sql": "SELECT 1" }));
    }
}
