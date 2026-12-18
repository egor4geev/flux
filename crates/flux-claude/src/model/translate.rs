//! Pure, I/O-free translator from Claude Code host-mode wire frames ([`crate::protocol`]) to
//! protocol-agnostic [`flux_agent::AgentEvent`]s, plus Claude's control-response builders.

use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Duration;

use serde_json::{Value, json};

use flux_agent::edits;
use flux_agent::factory::AgentEvent;
use flux_agent::mcp;
use flux_agent::session::{
    Activity, Answer, Notice, Pending, PendingKind, Question, QuestionOption, TaskItem,
    TaskProgress, TaskStatus, ToolCall, ToolResult, ToolState, TurnSummary,
};
use flux_agent::types::{ContextUsage, ImageAttachment, MessageLifecycle};

use crate::process::ProcessEvent;
use crate::protocol::{
    self, Block, BlockStart, CliRequest, HostRequest, Incoming, Lifecycle, Message, SessionState,
    StreamKind, System, TaskEvent, ToolPermission, TurnResult,
};
use crate::types::{PermissionMode, claude_efforts, claude_modes, rate_limits_from_usage};

/// The PostToolUse hook registered in `initialize`: delivers user-modified edit notes and new LSP
/// diagnostics back to Claude after Edit/MultiEdit/Write.
pub const EDIT_HOOK: &str = "flux-edit";

/// Timeout advertised to the CLI for [`EDIT_HOOK`].
pub const EDIT_HOOK_TIMEOUT: Duration = Duration::from_secs(30);

/// The PreToolUse hook that auto-allows Flux's own MCP server tools (`mcp__flux__*`).
pub const TOOLS_HOOK: &str = "flux-tools";

/// A user's modified edit up to this size is sent to Claude verbatim; longer ones send a note.
const MODIFIED_EDIT_TEXT_LIMIT: usize = 6_000;

/// Builds the `initialize` control request for Claude Code in host mode.
pub fn initialize_request(enable_mcp: bool) -> HostRequest {
    let mut fields = json!({
        "hooks": {
            "PostToolUse": [{
                "matcher": "Edit|MultiEdit|Write",
                "hookCallbackIds": [EDIT_HOOK],
                "timeout": EDIT_HOOK_TIMEOUT.as_secs(),
            }],
        },
    });
    if enable_mcp {
        fields["sdkMcpServers"] = json!([mcp::SERVER]);
        fields["hooks"]["PreToolUse"] = json!([{
            "matcher": format!("{}.*", mcp::claude_tool_name("")),
            "hookCallbackIds": [TOOLS_HOOK],
        }]);
    }
    HostRequest::Initialize(fields)
}

#[derive(Debug, Clone)]
enum StreamSlot {
    Text,
    Thinking,
    Tool { tool_use_id: String, name: String },
}

/// Stateful protocol translator for one Claude Code session (or transcript replay).
#[derive(Debug, Default)]
pub struct ClaudeTranslator {
    streaming: HashMap<usize, StreamSlot>,
    partial_inputs: HashMap<String, String>,
    started_tools: HashSet<String>,
    tool_calls: HashMap<String, ToolCall>,
    tool_inputs: HashMap<String, Value>,
    tool_states: HashMap<String, ToolState>,
    task_count: usize,
    pending: HashMap<String, Pending>,
    modified_edits: HashMap<String, String>,
    queued_uuids: HashSet<String>,
    working: bool,
    is_idle: bool,
    process_cost: f64,
    has_state_events: bool,
    quiet: usize,
}

impl ClaudeTranslator {
    pub fn new() -> Self {
        Self::default()
    }

    fn mark_working(&mut self) {
        self.working = true;
        self.is_idle = false;
    }

    /// Notes that the user sent a message (called before frames arrive so `working` / `queued`
    /// tracking matches the session).
    pub fn note_user_sent(&mut self, uuid: &str, immediate: bool) {
        if self.working && !immediate {
            self.queued_uuids.insert(uuid.to_string());
        } else {
            self.mark_working();
        }
    }

    /// Notes that `count` quiet `!` shell context messages were sent (`shouldQuery: false`); each
    /// produces an empty `result` frame that is suppressed rather than ending a turn.
    pub fn record_quiet(&mut self, count: usize) {
        self.quiet += count;
    }

    /// Translates the answer to `initialize` into [`AgentEvent::Ready`].
    pub fn translate_initialized(&mut self, response: &Value) -> AgentEvent {
        if !self.working {
            self.is_idle = true;
        }
        let current_mode = response["current_permission_mode"]
            .as_str()
            .and_then(PermissionMode::from_wire)
            .map(|mode| mode.wire().to_string())
            .or_else(|| Some(PermissionMode::Default.wire().to_string()));
        AgentEvent::Ready {
            session_id: None,
            version: None,
            account: response["account"]["email"].as_str().map(str::to_string),
            tier: None,
            models: protocol::models(&response["models"]),
            modes: claude_modes(),
            efforts: claude_efforts(),
            current_model: None,
            current_mode,
            current_effort: None,
            commands: protocol::commands(&response["commands"]),
        }
    }

    /// Translates the answer to `get_context_usage`.
    pub fn translate_context(response: &Value) -> Option<AgentEvent> {
        let used = response["totalTokens"].as_u64()?;
        let max = response["maxTokens"].as_u64()?;
        Some(AgentEvent::ContextUpdated(ContextUsage { used, max }))
    }

    /// Translates the answer to `get_usage`.
    pub fn translate_usage(response: &Value) -> Option<AgentEvent> {
        rate_limits_from_usage(response).map(AgentEvent::LimitsUpdated)
    }

    /// Removes pending `request_id`, records any modified edit note for [`Self::hook_response`],
    /// and builds the `can_use_tool` JSON response payload.
    pub fn answer_pending(&mut self, request_id: &str, answer: &Answer) -> Option<Value> {
        let pending = self.pending.remove(request_id)?;
        if let (Answer::Edit { text, .. }, PendingKind::Edit(proposal)) = (answer, &pending.kind)
            && proposal.proposed.as_deref().ok() != Some(text.as_str())
        {
            self.modified_edits.insert(
                pending.tool_use_id.clone(),
                modified_edit_note(&proposal.path, text),
            );
        }
        let state = match answer {
            Answer::Deny { .. } | Answer::KeepPlanning(_) => ToolState::Denied,
            _ => ToolState::Running,
        };
        self.tool_states.insert(pending.tool_use_id.clone(), state);
        Some(permission_response(&pending, answer))
    }

    /// Builds the response to a `PostToolUse` [`EDIT_HOOK`] callback (including any modified-edit
    /// note recorded when the user edited a proposed diff before accepting).
    pub fn hook_response(&mut self, input: &Value) -> Value {
        let tool_use_id = input["tool_use_id"].as_str().unwrap_or("");
        match self.modified_edits.remove(tool_use_id) {
            Some(note) if input["hook_event_name"] == "PostToolUse" => json!({
                "hookSpecificOutput": {
                    "hookEventName": "PostToolUse",
                    "additionalContext": note,
                },
            }),
            _ => json!({}),
        }
    }

    /// Translates one [`ProcessEvent`] into zero or more [`AgentEvent`]s.
    pub fn translate(&mut self, event: &ProcessEvent) -> Vec<AgentEvent> {
        match event {
            ProcessEvent::Frame(frame) => self.translate_frame(frame),
            ProcessEvent::Exited { code, stderr } => {
                self.streaming.clear();
                self.partial_inputs.clear();
                self.pending.clear();
                self.queued_uuids.clear();
                self.working = false;
                self.is_idle = false;
                self.process_cost = 0.0;
                self.quiet = 0;
                vec![AgentEvent::Exited {
                    code: *code,
                    stderr: stderr.clone(),
                }]
            }
        }
    }

    pub fn translate_frame(&mut self, frame: &Incoming) -> Vec<AgentEvent> {
        match frame {
            Incoming::System(system) => self.translate_system(system),
            Incoming::Stream(event) => {
                if event.parent_tool_use_id.is_some() {
                    return Vec::new();
                }
                self.translate_stream(&event.kind)
            }
            Incoming::Assistant(message) => self.translate_assistant(message),
            Incoming::User(message) => self.translate_user(message),
            Incoming::Result(result) => self.translate_result(result),
            Incoming::RateLimit(limits) => vec![AgentEvent::LimitsUpdated(limits.clone())],
            Incoming::Lifecycle { message, state } => self.translate_lifecycle(message, *state),
            Incoming::Request { id, request } => match request {
                CliRequest::CanUseTool(permission) => self.translate_permission(id, permission),
                _ => Vec::new(),
            },
            Incoming::Cancel { id } => {
                let Some(pending) = self.pending.remove(id) else {
                    return Vec::new();
                };
                self.tool_states
                    .insert(pending.tool_use_id, ToolState::Interrupted);
                vec![AgentEvent::PendingResolved {
                    request_id: pending.id,
                    interrupted: true,
                }]
            }
            Incoming::Response { .. } | Incoming::KeepAlive | Incoming::Unknown(_) => Vec::new(),
        }
    }

    fn translate_system(&mut self, system: &System) -> Vec<AgentEvent> {
        match system {
            System::Init(init) => vec![AgentEvent::SessionInit {
                session_id: (!init.session_id.is_empty()).then(|| init.session_id.clone()),
                model: (!init.model.is_empty()).then(|| init.model.clone()),
                mode: init.permission_mode.map(|mode| mode.wire().to_string()),
                effort: init.effort.map(|effort| effort.wire().to_string()),
                version: (!init.version.is_empty()).then(|| init.version.clone()),
                tools: init.tools.clone(),
                terminal_commands: init.terminal_commands.clone(),
                mcp_servers: init.mcp_servers.clone(),
            }],
            System::Status {
                status,
                permission_mode,
            } => {
                let mut events = Vec::new();
                if let Some(mode) = permission_mode {
                    events.push(AgentEvent::ConfigUpdated {
                        models: None,
                        modes: None,
                        efforts: None,
                        current_model: None,
                        current_mode: Some(mode.wire().to_string()),
                        current_effort: None,
                    });
                }
                match status.as_deref() {
                    Some("requesting") if self.pending.is_empty() => {
                        self.mark_working();
                        events.push(AgentEvent::Working(Activity::Requesting));
                    }
                    Some("compacting") => {
                        self.mark_working();
                        events.push(AgentEvent::Working(Activity::Compacting));
                    }
                    _ => {}
                }
                events
            }
            System::State(state) => {
                self.has_state_events = true;
                match state {
                    SessionState::Idle if self.is_idle => Vec::new(),
                    SessionState::Idle => {
                        self.working = false;
                        self.is_idle = true;
                        vec![AgentEvent::Idle]
                    }
                    SessionState::Running if self.quiet > 0 && !self.working => Vec::new(),
                    SessionState::Running => {
                        if !self.working {
                            self.working = true;
                            self.is_idle = false;
                            vec![AgentEvent::Working(Activity::Requesting)]
                        } else {
                            Vec::new()
                        }
                    }
                    SessionState::RequiresAction => {
                        self.working = true;
                        self.is_idle = false;
                        vec![AgentEvent::WaitingForUser]
                    }
                }
            }
            System::ThinkingTokens(tokens) => vec![AgentEvent::ThinkingTokens(*tokens)],
            System::Compacted {
                trigger,
                pre_tokens,
                post_tokens,
            } => vec![AgentEvent::Notice(Notice::Compacted {
                trigger: trigger.clone(),
                pre_tokens: *pre_tokens,
                post_tokens: *post_tokens,
            })],
            System::Task(event) => vec![translate_task_event(event)],
            System::BackgroundTasks(tasks) => {
                vec![AgentEvent::BackgroundTasksUpdated(tasks.clone())]
            }
            System::PermissionDenied {
                tool_use_id,
                tool_name,
                message,
            } => {
                self.tool_states
                    .insert(tool_use_id.clone(), ToolState::Denied);
                vec![
                    AgentEvent::ToolUpdate {
                        tool_use_id: tool_use_id.clone(),
                        state: Some(ToolState::Denied),
                        input: None,
                        call: None,
                        result: None,
                        task: None,
                    },
                    AgentEvent::Notice(Notice::Denied {
                        tool: tool_name.clone(),
                        message: message.clone(),
                    }),
                ]
            }
            System::Title(title) => vec![AgentEvent::TitleUpdated(title.clone())],
            System::Commands(commands) => vec![AgentEvent::CommandsUpdated(commands.clone())],
            System::ApiRetry {
                attempt,
                max_retries,
                error,
                ..
            } => {
                self.mark_working();
                vec![
                    AgentEvent::Working(Activity::Retrying {
                        attempt: *attempt,
                        max: *max_retries,
                    }),
                    AgentEvent::Notice(Notice::Retrying {
                        attempt: *attempt,
                        max: *max_retries,
                        error: error.clone(),
                    }),
                ]
            }
            System::Notice { level, text } => {
                if text.is_empty() {
                    return Vec::new();
                }
                vec![AgentEvent::Notice(Notice::Info {
                    level: level.clone(),
                    text: text.clone(),
                })]
            }
            System::Other { subtype, raw } => match subtype.as_str() {
                "model_refusal_fallback" | "model_refusal_no_fallback" => {
                    let text = raw["content"].as_str().unwrap_or("").to_string();
                    vec![AgentEvent::Notice(Notice::Info {
                        level: "warning".into(),
                        text,
                    })]
                }
                _ => Vec::new(),
            },
        }
    }

    fn translate_stream(&mut self, kind: &StreamKind) -> Vec<AgentEvent> {
        match kind {
            StreamKind::MessageStart { .. } => {
                self.streaming.clear();
                vec![AgentEvent::MessageStart]
            }
            StreamKind::BlockStart { index, block } => match block {
                BlockStart::Text => {
                    self.mark_working();
                    self.streaming.insert(*index, StreamSlot::Text);
                    vec![AgentEvent::TextStart]
                }
                BlockStart::Thinking => {
                    self.mark_working();
                    self.streaming.insert(*index, StreamSlot::Thinking);
                    vec![AgentEvent::ThinkingStart]
                }
                BlockStart::ToolUse { id, name } => {
                    self.mark_working();
                    self.streaming.insert(
                        *index,
                        StreamSlot::Tool {
                            tool_use_id: id.clone(),
                            name: name.clone(),
                        },
                    );
                    self.partial_inputs.insert(id.clone(), String::new());
                    self.started_tools.insert(id.clone());
                    self.tool_states.insert(id.clone(), ToolState::Streaming);
                    let call = parse_tool_call(name, &Value::Null);
                    self.tool_calls.insert(id.clone(), call.clone());
                    self.tool_inputs.insert(id.clone(), Value::Null);
                    vec![AgentEvent::ToolStart {
                        tool_use_id: id.clone(),
                        parent: None,
                        name: name.clone(),
                        input: Value::Null,
                        call,
                        state: ToolState::Streaming,
                        activity_label: Some(name.clone()),
                    }]
                }
                BlockStart::Other => Vec::new(),
            },
            StreamKind::TextDelta { index, text } => {
                if matches!(self.streaming.get(index), Some(StreamSlot::Text)) {
                    vec![AgentEvent::TextDelta(text.clone())]
                } else {
                    Vec::new()
                }
            }
            StreamKind::ThinkingDelta { index, text } => {
                if matches!(self.streaming.get(index), Some(StreamSlot::Thinking)) {
                    vec![AgentEvent::ThinkingDelta {
                        text: text.clone(),
                        tokens: None,
                    }]
                } else {
                    Vec::new()
                }
            }
            StreamKind::InputDelta { index, json } => {
                let Some(StreamSlot::Tool { tool_use_id, name }) = self.streaming.get(index) else {
                    return Vec::new();
                };
                if self.tool_states.get(tool_use_id) != Some(&ToolState::Streaming) {
                    return Vec::new();
                }
                let partial = self.partial_inputs.entry(tool_use_id.clone()).or_default();
                partial.push_str(json);
                let Some(input) = parse_partial_json(partial) else {
                    return Vec::new();
                };
                let call = parse_tool_call(name, &input);
                self.tool_calls.insert(tool_use_id.clone(), call.clone());
                self.tool_inputs.insert(tool_use_id.clone(), input.clone());
                vec![AgentEvent::ToolUpdate {
                    tool_use_id: tool_use_id.clone(),
                    state: None,
                    input: Some(input),
                    call: Some(call),
                    result: None,
                    task: None,
                }]
            }
            StreamKind::BlockStop { .. }
            | StreamKind::MessageDelta { .. }
            | StreamKind::MessageStop
            | StreamKind::Other => Vec::new(),
        }
    }

    fn translate_assistant(&mut self, message: &Message) -> Vec<AgentEvent> {
        if message.synthetic {
            let text = message
                .content
                .iter()
                .filter_map(|block| match block {
                    Block::Text(text) => Some(text.as_str()),
                    _ => None,
                })
                .collect::<Vec<_>>()
                .join("\n");
            return vec![AgentEvent::Notice(Notice::LocalCommand {
                text,
                raw: message.raw.clone(),
            })];
        }
        if let Some(kind) = &message.error {
            let text = message
                .content
                .iter()
                .find_map(|block| match block {
                    Block::Text(text) => Some(text.clone()),
                    _ => None,
                })
                .unwrap_or_default();
            return vec![
                AgentEvent::DropStreamedText,
                AgentEvent::Notice(Notice::Error {
                    kind: kind.clone(),
                    text,
                }),
            ];
        }
        let parent = message.parent_tool_use_id.clone();
        let mut events = Vec::new();
        for block in &message.content {
            match block {
                Block::Text(text) => events.push(AgentEvent::TextCommit {
                    text: text.clone(),
                    parent: parent.clone(),
                }),
                Block::Thinking(text) => events.push(AgentEvent::ThinkingCommit {
                    text: text.clone(),
                    parent: parent.clone(),
                }),
                Block::RedactedThinking => events.push(AgentEvent::ThinkingCommit {
                    text: String::new(),
                    parent: parent.clone(),
                }),
                Block::ToolUse { id, name, input } => {
                    let call = parse_tool_call(name, input);
                    self.partial_inputs.remove(id);
                    self.tool_calls.insert(id.clone(), call.clone());
                    self.tool_inputs.insert(id.clone(), input.clone());
                    if self.started_tools.insert(id.clone()) {
                        self.tool_states.insert(id.clone(), ToolState::Running);
                        events.push(AgentEvent::ToolStart {
                            tool_use_id: id.clone(),
                            parent: parent.clone(),
                            name: name.clone(),
                            input: input.clone(),
                            call,
                            state: ToolState::Running,
                            activity_label: parent.is_none().then(|| name.clone()),
                        });
                    } else {
                        let next_state = (self.tool_states.get(id) == Some(&ToolState::Streaming))
                            .then(|| {
                                self.tool_states.insert(id.clone(), ToolState::Running);
                                ToolState::Running
                            });
                        events.push(AgentEvent::ToolUpdate {
                            tool_use_id: id.clone(),
                            state: next_state,
                            input: Some(input.clone()),
                            call: Some(call),
                            result: None,
                            task: None,
                        });
                        if parent.is_none() {
                            self.mark_working();
                            events.push(AgentEvent::Working(Activity::Tool(name.clone())));
                        }
                    }
                    if let Some(task_event) = task_event_from_call(name, input) {
                        events.push(task_event);
                    }
                }
                _ => {}
            }
        }
        if message.aborted {
            events.push(AgentEvent::FinishStreaming);
        }
        events
    }

    fn translate_user(&mut self, message: &Message) -> Vec<AgentEvent> {
        if message.replay || message.is_meta {
            return Vec::new();
        }
        let mut events = Vec::new();
        for block in &message.content {
            match block {
                Block::ToolResult {
                    tool_use_id,
                    text,
                    images,
                    is_error,
                } => {
                    let structured = message
                        .tool_use_result
                        .as_ref()
                        .and_then(flux_agent::session::slim_tool_result);
                    let not_run = message
                        .non_executed
                        .iter()
                        .find(|(id, _)| id == tool_use_id)
                        .map(|(_, kind)| kind.as_str());
                    let prev_state = self
                        .tool_states
                        .get(tool_use_id)
                        .copied()
                        .unwrap_or(ToolState::Running);
                    let next_state = match (prev_state, not_run, *is_error) {
                        (ToolState::Denied | ToolState::Interrupted, _, _) => prev_state,
                        (_, Some("user-rejected"), _) => ToolState::Interrupted,
                        (_, Some(_), _) => ToolState::Denied,
                        (_, None, true) => ToolState::Failed,
                        (_, None, false) => ToolState::Done,
                    };
                    self.tool_states.insert(tool_use_id.clone(), next_state);
                    // The bytes go to the picture cache (`picture_store`): a restored chat
                    // doesn't keep every screenshot in memory.
                    let decoded_images: Vec<ImageAttachment> = images
                        .iter()
                        .map(|image| ImageAttachment {
                            media_type: image.media_type.clone(),
                            data: flux_agent::picture_store::from_base64(
                                &image.media_type,
                                &image.data,
                            )
                            .unwrap_or_else(|| image.data.as_bytes().to_vec().into()),
                        })
                        .collect();
                    events.push(AgentEvent::ToolUpdate {
                        tool_use_id: tool_use_id.clone(),
                        state: Some(next_state),
                        input: None,
                        call: None,
                        result: Some(ToolResult {
                            text: text.clone(),
                            is_error: *is_error,
                            images: decoded_images,
                            diffs: Vec::new(),
                            structured: structured.clone(),
                        }),
                        task: None,
                    });
                    if next_state == ToolState::Done
                        && let Some(ToolCall::TaskCreate { subject }) =
                            self.tool_calls.get(tool_use_id)
                    {
                        self.task_count += 1;
                        let id = structured
                            .as_ref()
                            .and_then(|result| result["task"]["id"].as_str())
                            .map(str::to_string)
                            .unwrap_or_else(|| self.task_count.to_string());
                        let active_form = self
                            .tool_inputs
                            .get(tool_use_id)
                            .and_then(|input| input["activeForm"].as_str())
                            .map(str::to_string);
                        events.push(AgentEvent::TaskCreated(TaskItem {
                            id,
                            subject: subject.clone(),
                            active_form,
                            status: TaskStatus::Pending,
                        }));
                    }
                }
                Block::Text(text) if text.starts_with("[Request interrupted by user") => {
                    events.push(AgentEvent::Interrupted);
                }
                _ => {}
            }
        }
        events
    }

    fn translate_result(&mut self, result: &TurnResult) -> Vec<AgentEvent> {
        if self.quiet > 0
            && result.num_turns == 0
            && !result.is_error
            && result.local_command.is_none()
            && result.text.as_deref().unwrap_or("").is_empty()
        {
            self.quiet -= 1;
            return Vec::new();
        }
        self.streaming.clear();
        self.partial_inputs.clear();
        let cost = (result.total_cost_usd - self.process_cost).max(0.0);
        self.process_cost = self.process_cost.max(result.total_cost_usd);
        let mut events = Vec::new();
        if let (Some(used), Some(max)) = (result.context_tokens, result.context_window)
            && used > 0
        {
            events.push(AgentEvent::ContextUpdated(ContextUsage { used, max }));
        }
        if result.local_command.is_none() {
            events.push(AgentEvent::TurnFinished(TurnSummary {
                duration: Duration::from_millis(result.duration_ms),
                cost_usd: cost,
                is_error: result.is_error,
                reason: result.terminal_reason.clone(),
                errors: result.errors.clone(),
                new_lsp_errors: None,
            }));
        }
        if !self.has_state_events && self.pending.is_empty() && self.queued_uuids.is_empty() {
            self.working = false;
            self.is_idle = true;
            events.push(AgentEvent::Idle);
        }
        events
    }

    fn translate_lifecycle(&mut self, uuid: &str, state: Lifecycle) -> Vec<AgentEvent> {
        let mapped = match state {
            Lifecycle::Queued => {
                self.queued_uuids.insert(uuid.to_string());
                MessageLifecycle::Queued
            }
            Lifecycle::Started => {
                self.queued_uuids.remove(uuid);
                self.mark_working();
                MessageLifecycle::Started
            }
            Lifecycle::Completed => {
                self.queued_uuids.remove(uuid);
                MessageLifecycle::Completed
            }
            Lifecycle::Cancelled => {
                self.queued_uuids.remove(uuid);
                MessageLifecycle::Cancelled
            }
        };
        vec![AgentEvent::UserLifecycle {
            uuid: uuid.to_string(),
            state: mapped,
        }]
    }

    fn translate_permission(&mut self, id: &str, permission: &ToolPermission) -> Vec<AgentEvent> {
        let kind = match permission.tool_name.as_str() {
            tool if edits::is_edit_tool(tool) => match edits::proposal(tool, &permission.input) {
                Some(proposal) => PendingKind::Edit(proposal),
                None => PendingKind::Tool,
            },
            "AskUserQuestion" => PendingKind::Questions(parse_questions(&permission.input)),
            "ExitPlanMode" => PendingKind::Plan {
                plan: permission.input["plan"].as_str().unwrap_or("").to_string(),
                path: permission.input["planFilePath"].as_str().map(PathBuf::from),
            },
            _ => PendingKind::Tool,
        };
        self.tool_states
            .insert(permission.tool_use_id.clone(), ToolState::Waiting);
        self.mark_working();
        let pending = Pending {
            id: id.to_string(),
            tool_use_id: permission.tool_use_id.clone(),
            tool: permission.tool_name.clone(),
            display_name: permission.display_name.clone(),
            description: permission.description.clone(),
            input: permission.input.clone(),
            kind,
            suggestions: permission.suggestions.clone(),
            permission_options: Vec::new(),
            blocked_path: permission.blocked_path.clone(),
            reason: permission.reason.clone(),
            default_to_no: permission.default_to_no,
            suppress_always_allow: permission.suppress_always_allow,
            from_agent: permission.agent_id.is_some(),
        };
        self.pending.insert(id.to_string(), pending.clone());
        vec![AgentEvent::PendingRequest(pending)]
    }
}

/// Parses a Claude Code tool call name and JSON input into a normalized [`ToolCall`].
pub fn parse_tool_call(name: &str, input: &Value) -> ToolCall {
    let text = |key: &str| input[key].as_str().unwrap_or("").to_string();
    let path = |key: &str| PathBuf::from(input[key].as_str().unwrap_or(""));
    match name {
        "Read" => ToolCall::Read {
            path: path("file_path"),
            offset: input["offset"].as_u64(),
            limit: input["limit"].as_u64(),
        },
        "Edit" => ToolCall::Edit {
            path: path("file_path"),
            old: text("old_string"),
            new: text("new_string"),
            replace_all: input["replace_all"].as_bool().unwrap_or(false),
        },
        "MultiEdit" => ToolCall::Edit {
            path: path("file_path"),
            old: String::new(),
            new: String::new(),
            replace_all: false,
        },
        "Write" => ToolCall::Write {
            path: path("file_path"),
            content: text("content"),
        },
        "NotebookEdit" => ToolCall::NotebookEdit {
            path: path("notebook_path"),
        },
        "Bash" => ToolCall::Command {
            command: text("command"),
            description: input["description"].as_str().map(str::to_string),
            background: input["run_in_background"].as_bool().unwrap_or(false),
        },
        "Grep" => ToolCall::Search {
            pattern: text("pattern"),
            path: input["path"].as_str().map(str::to_string),
        },
        "Glob" => ToolCall::Glob {
            pattern: text("pattern"),
        },
        "WebFetch" => ToolCall::WebFetch { url: text("url") },
        "WebSearch" => ToolCall::WebSearch {
            query: text("query"),
        },
        "Agent" | "Task" => ToolCall::Subagent {
            description: text("description"),
            subagent_type: input["subagent_type"].as_str().map(str::to_string),
            prompt: text("prompt"),
            background: input["run_in_background"].as_bool().unwrap_or(false),
        },
        "TaskCreate" => ToolCall::TaskCreate {
            subject: text("subject"),
        },
        "TaskUpdate" => ToolCall::TaskUpdate {
            task_id: text("taskId"),
            status: input["status"].as_str().map(str::to_string),
        },
        "TodoWrite" => ToolCall::TodoWrite {
            todos: parse_todos(input),
        },
        "AskUserQuestion" => ToolCall::AskUserQuestion {
            questions: parse_questions(input),
        },
        "ExitPlanMode" => ToolCall::ExitPlanMode { plan: text("plan") },
        "EnterPlanMode" => ToolCall::EnterPlanMode,
        "Skill" => ToolCall::Skill {
            name: text("skill"),
        },
        _ => match name
            .strip_prefix("mcp__")
            .and_then(|rest| rest.split_once("__"))
        {
            Some((server, tool)) => ToolCall::Mcp {
                server: server.to_string(),
                tool: tool.to_string(),
            },
            None => ToolCall::Other {
                title: name.to_string(),
            },
        },
    }
}

fn parse_todos(input: &Value) -> Vec<TaskItem> {
    input["todos"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
        .map(|(index, todo)| TaskItem {
            id: (index + 1).to_string(),
            subject: todo["content"].as_str().unwrap_or("").to_string(),
            active_form: todo["activeForm"].as_str().map(str::to_string),
            status: TaskStatus::from_wire(todo["status"].as_str().unwrap_or("")),
        })
        .collect()
}

/// Parses Claude's `AskUserQuestion` JSON input into [`Question`]s.
pub fn parse_questions(input: &Value) -> Vec<Question> {
    input["questions"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|question| Question {
            question: question["question"].as_str().unwrap_or("").to_string(),
            header: question["header"].as_str().unwrap_or("").to_string(),
            options: question["options"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|option| {
                    let label = option["label"].as_str().unwrap_or("").to_string();
                    QuestionOption {
                        value: label.clone(),
                        label,
                        description: option["description"].as_str().unwrap_or("").to_string(),
                        preview: option["preview"].as_str().map(str::to_string),
                    }
                })
                .collect(),
            multi_select: question["multiSelect"].as_bool().unwrap_or(false),
        })
        .collect()
}

fn task_event_from_call(name: &str, input: &Value) -> Option<AgentEvent> {
    match name {
        "TaskUpdate" => {
            let id = input["taskId"].as_str().unwrap_or("").to_string();
            let deleted = input["status"].as_str() == Some("deleted");
            let status = if deleted {
                None
            } else {
                input["status"].as_str().map(TaskStatus::from_wire)
            };
            Some(AgentEvent::TaskUpdated {
                id,
                status,
                deleted,
                subject: input["subject"].as_str().map(str::to_string),
                active_form: input["activeForm"].as_str().map(str::to_string),
            })
        }
        "TodoWrite" => Some(AgentEvent::TasksUpdated(parse_todos(input))),
        _ => None,
    }
}

fn translate_task_event(event: &TaskEvent) -> AgentEvent {
    AgentEvent::ToolTaskProgress {
        task_id: event.task_id.clone(),
        tool_use_id: event.tool_use_id.clone(),
        progress: TaskProgress {
            description: event.description.clone(),
            last_tool: event.last_tool.clone(),
            tokens: event.tokens,
            tool_uses: event.tool_uses,
            status: event.status.clone(),
            summary: event.summary.clone(),
            background: event.background,
        },
    }
}

/// Formats the `can_use_tool` response JSON for a [`Pending`] request and [`Answer`].
pub fn permission_response(pending: &Pending, answer: &Answer) -> Value {
    let allow = |input: Value, remember: &[Value]| {
        let mut response = json!({ "behavior": "allow", "updatedInput": input });
        if !remember.is_empty() {
            response["updatedPermissions"] = Value::from(remember.to_vec());
        }
        response
    };
    match answer {
        Answer::Allow { remember } => allow(pending.input.clone(), remember),
        Answer::Deny { message, interrupt } => {
            let mut response = json!({ "behavior": "deny", "message": message });
            if *interrupt {
                response["interrupt"] = Value::Bool(true);
            }
            response
        }
        Answer::Edit { text, remember } => {
            let (original, proposed) = match &pending.kind {
                PendingKind::Edit(proposal) => (
                    proposal.original.as_deref(),
                    proposal.proposed.as_deref().ok(),
                ),
                _ => (None, None),
            };
            let input =
                edits::updated_input(&pending.tool, &pending.input, original, proposed, text);
            allow(input, remember)
        }
        Answer::Answers(answers) => {
            let mut input = pending.input.clone();
            let mut map = serde_json::Map::new();
            for (question, answer) in answers {
                let joined = match map.get(question).and_then(Value::as_str) {
                    Some(previous) => format!("{previous}, {answer}"),
                    None => answer.clone(),
                };
                map.insert(question.clone(), Value::from(joined));
            }
            input["answers"] = Value::Object(map);
            allow(input, &[])
        }
        Answer::ApprovePlan { accept_edits } => {
            let remember = if *accept_edits {
                vec![json!({ "type": "setMode", "mode": "acceptEdits", "destination": "session" })]
            } else {
                Vec::new()
            };
            allow(pending.input.clone(), &remember)
        }
        Answer::KeepPlanning(feedback) => json!({ "behavior": "deny", "message": feedback }),
        Answer::ChooseOption { .. } => allow(pending.input.clone(), &[]),
    }
}

/// Extracts the edited file path from a `PostToolUse` hook payload.
pub fn edited_path(input: &Value) -> Option<PathBuf> {
    if input["hook_event_name"] != "PostToolUse"
        || !matches!(
            input["tool_name"].as_str(),
            Some("Edit" | "MultiEdit" | "Write")
        )
    {
        return None;
    }
    input["tool_input"]["file_path"]
        .as_str()
        .filter(|path| !path.is_empty())
        .map(PathBuf::from)
}

fn modified_edit_note(path: &std::path::Path, text: &str) -> String {
    let path = path.display();
    if text.len() <= MODIFIED_EDIT_TEXT_LIMIT {
        format!(
            "The user changed your edit of {path} before it was applied, so the file does NOT \
             contain your proposed text. This is the file as it is now:\n\n```\n{text}\n```"
        )
    } else {
        format!(
            "The user changed your edit of {path} before it was applied, so the file does NOT \
             contain your proposed text. Read the file again before relying on its content."
        )
    }
}

/// Parses an unfinished tool-input JSON string by closing open strings/containers.
pub fn parse_partial_json(text: &str) -> Option<Value> {
    let mut candidate = text.trim_end().to_string();
    for _ in 0..4 {
        if candidate.is_empty() {
            return None;
        }
        if let Some(value) = close_and_parse(&candidate) {
            return Some(value);
        }
        let cut = last_separator(&candidate)?;
        candidate.truncate(cut);
    }
    None
}

fn close_and_parse(text: &str) -> Option<Value> {
    let mut closers = Vec::new();
    let (mut in_string, mut escaped) = (false, false);
    for c in text.chars() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            '{' => closers.push('}'),
            '[' => closers.push(']'),
            '}' | ']' => {
                closers.pop();
            }
            _ => {}
        }
    }
    let mut closed = text.to_string();
    if in_string {
        if escaped {
            closed.pop();
        }
        closed.push('"');
    } else if closed.ends_with(':') {
        closed.push_str("null");
    } else if closed.ends_with(',') {
        closed.pop();
    }
    closed.extend(closers.iter().rev());
    serde_json::from_str(&closed).ok()
}

fn last_separator(text: &str) -> Option<usize> {
    let (mut in_string, mut escaped) = (false, false);
    let mut last = None;
    for (index, c) in text.char_indices() {
        if in_string {
            match c {
                _ if escaped => escaped = false,
                '\\' => escaped = true,
                '"' => in_string = false,
                _ => {}
            }
            continue;
        }
        match c {
            '"' => in_string = true,
            ',' => last = Some(index),
            _ => {}
        }
    }
    last
}

#[cfg(test)]
mod tests {
    use super::*;
    use flux_agent::edits::EditProposal;

    #[test]
    fn unfinished_tool_input_shows_what_is_known() {
        assert_eq!(
            parse_partial_json(r#"{"command": "cargo te"#),
            Some(json!({ "command": "cargo te" }))
        );
        assert_eq!(
            parse_partial_json(r#"{"command": "cargo test", "descri"#),
            Some(json!({ "command": "cargo test" }))
        );
        assert_eq!(
            parse_partial_json(r#"{"command": "x", "description":"#),
            Some(json!({ "command": "x", "description": null }))
        );
        assert_eq!(
            parse_partial_json(r#"{"file_path": "/a/b.rs", "edits": [{"old_string": "a\"b"#),
            Some(json!({ "file_path": "/a/b.rs", "edits": [{ "old_string": "a\"b" }] }))
        );
        assert_eq!(parse_partial_json("{"), Some(json!({})));
        assert_eq!(parse_partial_json(""), None);
    }

    #[test]
    fn a_changed_edit_is_told_to_claude_once() {
        let mut translator = ClaudeTranslator::new();
        let input = json!({ "file_path": "/p/a.txt", "old_string": "red", "new_string": "blue" });
        translator.pending.insert(
            "r1".into(),
            Pending {
                id: "r1".into(),
                tool_use_id: "t1".into(),
                tool: "Edit".into(),
                display_name: "Edit".into(),
                description: None,
                input,
                kind: PendingKind::Edit(EditProposal {
                    path: PathBuf::from("/p/a.txt"),
                    original: Some("color = red\n".into()),
                    proposed: Ok("color = blue\n".into()),
                }),
                suggestions: Vec::new(),
                permission_options: Vec::new(),
                blocked_path: None,
                reason: None,
                default_to_no: false,
                suppress_always_allow: false,
                from_agent: false,
            },
        );
        let answer = Answer::Edit {
            text: "color = green\n".into(),
            remember: Vec::new(),
        };
        let response = translator.answer_pending("r1", &answer).unwrap();
        assert_eq!(response["updatedInput"]["new_string"], "color = green\n");
        let hook = json!({ "hook_event_name": "PostToolUse", "tool_use_id": "t1" });
        let told = translator.hook_response(&hook);
        let note = told["hookSpecificOutput"]["additionalContext"]
            .as_str()
            .unwrap();
        assert!(note.contains("color = green"));
        assert_eq!(translator.hook_response(&hook), json!({}));
    }

    #[test]
    fn multi_select_answers_are_joined() {
        let pending = Pending {
            id: "r".into(),
            tool_use_id: "t".into(),
            tool: "AskUserQuestion".into(),
            display_name: "AskUserQuestion".into(),
            description: None,
            input: json!({ "questions": [] }),
            kind: PendingKind::Questions(Vec::new()),
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: false,
            from_agent: false,
        };
        let answer = Answer::Answers(vec![
            ("Which?".into(), "A".into()),
            ("Which?".into(), "B".into()),
            ("Color?".into(), "Red".into()),
        ]);
        let response = permission_response(&pending, &answer);
        assert_eq!(response["updatedInput"]["answers"]["Which?"], "A, B");
        assert_eq!(response["updatedInput"]["answers"]["Color?"], "Red");
    }
}
