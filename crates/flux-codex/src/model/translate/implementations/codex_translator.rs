use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use flux_agent::{
    Activity, AgentEvent, Answer, ContextUsage, FileDiff, Notice, Pending, PendingKind,
    PermissionOption, PermissionOptionKind, Question, QuestionOption, TaskItem, TaskProgress,
    TaskStatus, ToolCall, ToolResult, ToolState,
};
use serde_json::{Map, Value, json};

use crate::diff::{
    FileChangeKind, build_edit_proposal, parse_file_changes, reconstruct_file_diffs,
    snapshot_before, structured_patch,
};
use crate::model::translate::{
    CodexTranslator, PendingCodexRequest, RequestAction, TrackedFileChange, append_capped,
    build_command_options, build_image_generation_call, command_activity_label,
    describe_file_changes, describe_requested_permissions, display_command,
    extract_dynamic_content, extract_generated_images, extract_mcp_content, extract_reasoning_text,
    format_inline_questions, parse_retry_counts, parse_user_message_content, pick_accept_decision,
    qualified_mcp_name, reads_imagegen_skill, summarize_file_changes, truncate_chars,
    turn_finished,
};
use crate::protocol::{parse_rate_limits, unix_ms_to_system_time};

/// Maximum bytes of streamed command output kept per running command item.
const MAX_BUFFERED_OUTPUT: usize = 512 * 1024;

impl CodexTranslator {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn for_replay(history_diffs: HashMap<String, Vec<FileDiff>>) -> Self {
        Self {
            replaying: true,
            history_diffs,
            ..Self::default()
        }
    }

    /// The session's project folder, for the file names of its changes.
    pub fn set_cwd(&mut self, cwd: impl Into<PathBuf>) {
        self.cwd = Some(cwd.into());
    }

    /// Codex's home folder, as `initialize` reported it.
    pub fn set_codex_home(&mut self, home: Option<PathBuf>) {
        self.codex_home = home;
    }

    /// Commands are approved without asking (Flux's «Bypass» mode): nothing waits for the user.
    pub fn auto_approves_commands(&self) -> bool {
        self.bypass_permissions
    }

    /// Keeps the project's state taken before the command `item_id` may run outside the sandbox.
    pub fn keep_command_snapshot(&mut self, item_id: String, snapshot: crate::worktree::Snapshot) {
        self.command_snapshots.insert(item_id, snapshot);
    }

    /// The snapshot of the command an `item/completed` notification ends, if one was kept.
    pub fn take_command_snapshot(
        &mut self,
        params: &Value,
    ) -> Option<(String, crate::worktree::Snapshot)> {
        let item = &params["item"];
        if item["type"].as_str() != Some("commandExecution") {
            return None;
        }
        let id = item["id"].as_str()?;
        let snapshot = self.command_snapshots.remove(id)?;
        // A declined command changed nothing.
        (item["status"].as_str() != Some("declined")).then(|| (id.to_string(), snapshot))
    }

    /// What the command `item_id` changed: its result reports them like an edit's.
    pub fn put_command_changes(&mut self, item_id: String, diffs: Vec<FileDiff>) {
        if !diffs.is_empty() {
            self.command_changes.insert(item_id, diffs);
        }
    }

    pub fn set_main_thread_id(&mut self, thread_id: impl Into<String>) {
        self.main_thread_id = Some(thread_id.into());
    }

    pub fn main_thread_id(&self) -> Option<&str> {
        self.main_thread_id.as_deref()
    }

    pub fn active_turn_id(&self) -> Option<&str> {
        self.active_turn_id.as_deref()
    }

    pub fn set_active_turn_id(&mut self, turn_id: Option<String>) {
        if turn_id.is_some() && self.turn_started_at.is_none() {
            self.turn_started_at = Some(Instant::now());
        } else if turn_id.is_none() {
            self.turn_started_at = None;
        }
        self.active_turn_id = turn_id;
    }

    pub fn set_auto_approve_edits(&mut self, on: bool) {
        self.auto_approve_edits = on;
    }

    pub fn set_bypass_permissions(&mut self, on: bool) {
        self.bypass_permissions = on;
    }

    pub fn bypass_permissions(&self) -> bool {
        self.bypass_permissions
    }

    pub fn note_user_prompt(&mut self, text: &str) {
        if !text.trim().is_empty() {
            self.last_user_prompt = text.trim().to_string();
        }
    }

    /// Clears all in-flight pending requests (e.g. on user-initiated `turn/interrupt`).
    pub fn clear_pending(&mut self, interrupted: bool) -> Vec<AgentEvent> {
        self.answered_requests.clear();
        self.pending_requests
            .drain()
            .map(|(request_id, _)| AgentEvent::PendingResolved {
                request_id,
                interrupted,
            })
            .collect()
    }

    /// Translates one Codex app-server notification into zero or more [`AgentEvent`]s.
    pub fn translate_notification(&mut self, method: &str, params: &Value) -> Vec<AgentEvent> {
        match method {
            "thread/started" => {
                if self.main_thread_id.is_none()
                    && let Some(id) = params["thread"]["id"].as_str().filter(|s| !s.is_empty())
                {
                    self.main_thread_id = Some(id.to_string());
                }
                Vec::new()
            }
            "thread/name/updated" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                let Some(name) = params["threadName"]
                    .as_str()
                    .or_else(|| params["name"].as_str())
                else {
                    return Vec::new();
                };
                vec![AgentEvent::TitleUpdated(name.to_string())]
            }
            "thread/tokenUsage/updated" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                self.translate_token_usage(params).into_iter().collect()
            }
            "account/rateLimits/updated" => parse_rate_limits(params)
                .map(AgentEvent::LimitsUpdated)
                .into_iter()
                .collect(),
            "thread/settings/updated" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                self.translate_settings_updated(params)
            }
            "thread/compacted" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                vec![AgentEvent::Notice(Notice::Compacted {
                    trigger: "auto".into(),
                    pre_tokens: None,
                    post_tokens: None,
                })]
            }
            "turn/started" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                if let Some(turn_id) = params["turn"]["id"].as_str().filter(|s| !s.is_empty()) {
                    self.active_turn_id = Some(turn_id.to_string());
                }
                self.turn_started_at = Some(Instant::now());
                self.retry_attempt = 0;
                vec![AgentEvent::Working(Activity::Requesting)]
            }
            "turn/completed" => self.translate_turn_completed(params),
            "turn/plan/updated" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                self.translate_turn_plan(params)
            }
            // Ignore aggregate turn diffs: per-item `fileChange` is the single source of truth
            // (`PROTOCOL.md`).
            "turn/diff/updated" => Vec::new(),
            "item/started" => {
                let thread_id = params["threadId"].as_str();
                self.translate_item_started(&params["item"], thread_id)
            }
            "item/completed" => {
                let thread_id = params["threadId"].as_str();
                self.translate_item_completed(&params["item"], thread_id)
            }
            "item/agentMessage/delta" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                let item_id = params["itemId"].as_str().unwrap_or_default();
                let delta = params["delta"].as_str().unwrap_or_default();
                if delta.is_empty() || self.completed_items.contains(item_id) {
                    return Vec::new();
                }
                if !item_id.is_empty() {
                    self.streamed_text_items.insert(item_id.to_string());
                }
                vec![AgentEvent::TextDelta(delta.to_string())]
            }
            "item/plan/delta" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                let item_id = params["itemId"].as_str().unwrap_or_default();
                let delta = params["delta"].as_str().unwrap_or_default();
                if delta.is_empty() || self.completed_items.contains(item_id) {
                    return Vec::new();
                }
                if !item_id.is_empty() {
                    self.streamed_text_items.insert(item_id.to_string());
                }
                vec![AgentEvent::TextDelta(delta.to_string())]
            }
            "item/reasoning/summaryTextDelta" | "item/reasoning/textDelta" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                let item_id = params["itemId"].as_str().unwrap_or_default();
                let delta = params["delta"].as_str().unwrap_or_default();
                if delta.is_empty() || self.completed_items.contains(item_id) {
                    return Vec::new();
                }
                if !item_id.is_empty() {
                    self.streamed_reasoning_items.insert(item_id.to_string());
                }
                vec![AgentEvent::ThinkingDelta {
                    text: delta.to_string(),
                    tokens: None,
                }]
            }
            "item/commandExecution/outputDelta" => {
                let item_id = params["itemId"].as_str().unwrap_or_default();
                let delta = params["delta"].as_str().unwrap_or_default();
                if item_id.is_empty() || delta.is_empty() {
                    return Vec::new();
                }
                let buf = self.command_outputs.entry(item_id.to_string()).or_default();
                append_capped(buf, delta, MAX_BUFFERED_OUTPUT);
                Vec::new()
            }
            "item/fileChange/patchUpdated" => self.translate_patch_updated(params),
            "item/mcpToolCall/progress" => {
                if !self.is_main_thread(params["threadId"].as_str()) {
                    return Vec::new();
                }
                let message = params["message"].as_str().unwrap_or_default().trim();
                if message.is_empty() {
                    Vec::new()
                } else {
                    vec![AgentEvent::Working(Activity::Tool(message.to_string()))]
                }
            }
            "serverRequest/resolved" => self.translate_server_request_resolved(params),
            "error" => self.translate_error_notification(params),
            _ => Vec::new(),
        }
    }

    /// Translates one paginated history item (from `thread/items/list`) into [`AgentEvent`]s.
    pub fn translate_history_item(&mut self, item: &Value) -> Vec<AgentEvent> {
        self.translate_item_completed(item, self.main_thread_id.clone().as_deref())
    }

    /// Translates one server -> client JSON-RPC request into either an automatic reply or a
    /// [`Pending`] user interaction card.
    pub fn translate_request(&mut self, id: Value, method: &str, params: &Value) -> RequestAction {
        match method {
            "item/fileChange/requestApproval" => self.translate_file_change_approval(id, params),
            "item/commandExecution/requestApproval" => self.translate_command_approval(id, params),
            "item/permissions/requestApproval" => self.translate_permissions_approval(id, params),
            "item/tool/requestUserInput" => self.translate_user_input_request(id, params),
            "mcpServer/elicitation/request" => RequestAction::AutoRespond {
                rpc_id: id,
                result: json!({ "action": "decline" }),
            },
            _ => RequestAction::EmitEvents(Vec::new()),
        }
    }

    /// Encodes the user's [`Answer`] to a previously emitted [`Pending`] card back into
    /// `(rpc_id, result)` for `AppServerProcess::respond`.
    pub fn encode_answer(&mut self, request_id: &str, answer: &Answer) -> Option<(Value, Value)> {
        let pending = self.pending_requests.remove(request_id)?;
        self.answered_requests
            .insert(request_id.to_string(), pending.rpc_id().clone());
        match pending {
            PendingCodexRequest::FileChangeApproval { rpc_id, options } => {
                let decision = match answer {
                    Answer::ChooseOption { option_id } => options
                        .get(option_id)
                        .cloned()
                        .unwrap_or_else(|| json!(option_id)),
                    Answer::Allow { .. } | Answer::Edit { .. } => json!("accept"),
                    Answer::Deny {
                        interrupt: true, ..
                    } => json!("cancel"),
                    Answer::Deny {
                        interrupt: false, ..
                    } => json!("decline"),
                    _ => json!("decline"),
                };
                Some((rpc_id, json!({ "decision": decision })))
            }
            PendingCodexRequest::CommandApproval {
                rpc_id,
                options,
                has_cancel,
            } => {
                let decision = match answer {
                    Answer::ChooseOption { option_id } => options
                        .get(option_id)
                        .cloned()
                        .unwrap_or_else(|| json!(option_id)),
                    Answer::Allow { .. } => json!("accept"),
                    Answer::Deny {
                        interrupt: true, ..
                    } if has_cancel => json!("cancel"),
                    Answer::Deny { .. } => json!("decline"),
                    _ => json!("decline"),
                };
                Some((rpc_id, json!({ "decision": decision })))
            }
            PendingCodexRequest::PermissionsApproval {
                rpc_id,
                requested_permissions,
            } => {
                // Scoped to the current turn only; never grant persistent permissions silently
                // (`PROTOCOL.md`).
                let permissions = match answer {
                    Answer::Allow { .. } => requested_permissions,
                    Answer::ChooseOption { option_id } if option_id == "allow" => {
                        requested_permissions
                    }
                    _ => json!({}),
                };
                Some((
                    rpc_id,
                    json!({
                        "permissions": permissions,
                        "scope": "turn",
                    }),
                ))
            }
            PendingCodexRequest::UserInput { rpc_id, questions } => {
                let mut answers_map = Map::new();
                if let Answer::Answers(pairs) = answer {
                    for (idx, (q_text, chosen)) in pairs.iter().enumerate() {
                        let qid = questions
                            .iter()
                            .find(|(text, _)| text == q_text)
                            .or_else(|| questions.get(idx))
                            .map(|(_, id)| id.clone())
                            .unwrap_or_else(|| q_text.clone());
                        let values: Vec<String> = if chosen.trim().is_empty() {
                            Vec::new()
                        } else {
                            vec![chosen.clone()]
                        };
                        answers_map.insert(qid, json!({ "answers": values }));
                    }
                }
                Some((rpc_id, json!({ "answers": answers_map })))
            }
        }
    }

    // --- Internal item translators ---

    /// Where Codex saves a generated image of `thread` (`<home>/generated_images/<thread>/<item>.png`):
    /// the bytes for an item that names only a `fileId` and no readable `savedPath`.
    fn generated_image_file(&self, item: &Value, thread_id: Option<&str>) -> Option<PathBuf> {
        let home = self.codex_home.as_ref()?;
        let thread = thread_id.or(self.main_thread_id.as_deref())?;
        let id = item["id"].as_str().filter(|id| !id.is_empty())?;
        // Ids come from the CLI: never let one lead out of the images folder.
        let plain = |part: &str| {
            !part.is_empty()
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        };
        (plain(thread) && plain(id)).then(|| {
            home.join("generated_images")
                .join(thread)
                .join(format!("{id}.png"))
        })
    }

    fn is_main_thread(&self, thread_id: Option<&str>) -> bool {
        match (&self.main_thread_id, thread_id) {
            (Some(main), Some(tid)) => main == tid,
            _ => true,
        }
    }

    fn parent_for_thread(&self, thread_id: Option<&str>) -> Option<String> {
        let tid = thread_id?;
        if self.is_main_thread(Some(tid)) {
            return None;
        }
        self.subagent_tools.get(tid).cloned()
    }

    fn next_request_id(&mut self, prefix: &str) -> String {
        self.next_req += 1;
        format!("codex-{prefix}-{}", self.next_req)
    }

    fn translate_item_started(&mut self, item: &Value, thread_id: Option<&str>) -> Vec<AgentEvent> {
        let kind = item["type"].as_str().unwrap_or_default();
        let id = item["id"].as_str().unwrap_or_default();
        if kind.is_empty() || id.is_empty() {
            return Vec::new();
        }
        let parent = self.parent_for_thread(thread_id);
        let is_child = thread_id.is_some() && !self.is_main_thread(thread_id);
        if is_child && parent.is_none() {
            return Vec::new();
        }

        match kind {
            "userMessage" => {
                let (text, images) = parse_user_message_content(&item["content"]);
                if !self.replaying {
                    self.note_user_prompt(&text);
                    return Vec::new();
                }
                self.started_items.insert(id.to_string());
                let at = item["startedAtMs"]
                    .as_i64()
                    .and_then(unix_ms_to_system_time);
                vec![AgentEvent::UserReplay {
                    uuid: Some(id.to_string()),
                    text,
                    images,
                    at,
                }]
            }
            "agentMessage" => {
                if parent.is_none() {
                    vec![AgentEvent::MessageStart]
                } else {
                    Vec::new()
                }
            }
            "plan" => {
                if parent.is_none() {
                    vec![AgentEvent::TextStart]
                } else {
                    Vec::new()
                }
            }
            // Do not open an empty thinking block until actual summary/text deltas arrive
            // (`PROTOCOL.md`): Codex 0.178 with a ChatGPT login sends the item with an empty
            // summary even when asked for a detailed one. The status line still says the model
            // thinks.
            "reasoning" if parent.is_none() && !self.replaying => {
                vec![AgentEvent::Working(Activity::Thinking { tokens: 0 })]
            }
            "reasoning" => Vec::new(),
            "commandExecution" => {
                self.started_items.insert(id.to_string());
                let command = display_command(item["command"].as_str().unwrap_or_default());
                let cwd = item["cwd"].as_str().unwrap_or_default().to_string();
                let (name, label, call) = if reads_imagegen_skill(&command) {
                    (
                        "Skill",
                        "imagegen".to_string(),
                        ToolCall::Skill {
                            name: "imagegen".into(),
                        },
                    )
                } else {
                    (
                        "Bash",
                        command_activity_label(&command),
                        ToolCall::Command {
                            command: command.clone(),
                            description: None,
                            background: false,
                        },
                    )
                };
                vec![AgentEvent::ToolStart {
                    tool_use_id: id.to_string(),
                    parent,
                    name: name.into(),
                    input: json!({ "command": command, "cwd": cwd }),
                    call,
                    state: ToolState::Running,
                    activity_label: Some(label),
                }]
            }
            "fileChange" => {
                let changes = parse_file_changes(&item["changes"]);
                let pre_snapshots = if self.replaying {
                    HashMap::new()
                } else {
                    snapshot_before(&changes)
                };
                let (name, call, input, label) = describe_file_changes(&changes);
                self.file_changes.insert(
                    id.to_string(),
                    TrackedFileChange {
                        changes,
                        pre_snapshots,
                    },
                );
                self.started_items.insert(id.to_string());
                vec![AgentEvent::ToolStart {
                    tool_use_id: id.to_string(),
                    parent,
                    name,
                    input,
                    call,
                    state: ToolState::Running,
                    activity_label: Some(label),
                }]
            }
            "mcpToolCall" => {
                self.started_items.insert(id.to_string());
                let server = item["server"].as_str().unwrap_or("mcp").to_string();
                let tool = item["tool"].as_str().unwrap_or("tool").to_string();
                let arguments = item.get("arguments").cloned().unwrap_or(json!({}));
                let qualified = qualified_mcp_name(&server, &tool);
                let label = format!("{server}:{tool}");
                vec![AgentEvent::ToolStart {
                    tool_use_id: id.to_string(),
                    parent,
                    name: qualified,
                    input: arguments,
                    call: ToolCall::Mcp { server, tool },
                    state: ToolState::Running,
                    activity_label: Some(label),
                }]
            }
            "dynamicToolCall" => {
                self.started_items.insert(id.to_string());
                let tool = item["tool"].as_str().unwrap_or("tool").to_string();
                let namespace = item["namespace"]
                    .as_str()
                    .filter(|s| !s.is_empty())
                    .map(str::to_string);
                let arguments = item.get("arguments").cloned().unwrap_or(json!({}));
                let call = match namespace {
                    Some(server) => ToolCall::Mcp {
                        server,
                        tool: tool.clone(),
                    },
                    None => ToolCall::Other {
                        title: tool.clone(),
                    },
                };
                vec![AgentEvent::ToolStart {
                    tool_use_id: id.to_string(),
                    parent,
                    name: tool.clone(),
                    input: arguments,
                    call,
                    state: ToolState::Running,
                    activity_label: Some(tool),
                }]
            }
            "webSearch" => {
                self.started_items.insert(id.to_string());
                let query = item["query"].as_str().unwrap_or_default().to_string();
                vec![AgentEvent::ToolStart {
                    tool_use_id: id.to_string(),
                    parent,
                    name: "WebSearch".into(),
                    input: json!({ "query": query }),
                    call: ToolCall::WebSearch {
                        query: query.clone(),
                    },
                    state: ToolState::Running,
                    activity_label: Some("WebSearch".into()),
                }]
            }
            "imageView" => {
                self.started_items.insert(id.to_string());
                let path = PathBuf::from(item["path"].as_str().unwrap_or_default());
                vec![AgentEvent::ToolStart {
                    tool_use_id: id.to_string(),
                    parent,
                    name: "Read".into(),
                    input: json!({ "file_path": path.to_string_lossy() }),
                    call: ToolCall::Read {
                        path,
                        offset: None,
                        limit: None,
                    },
                    state: ToolState::Running,
                    activity_label: Some("Viewing image".into()),
                }]
            }
            "imageGeneration" => {
                self.started_items.insert(id.to_string());
                let call = build_image_generation_call(item, &self.last_user_prompt);
                vec![AgentEvent::ToolStart {
                    tool_use_id: id.to_string(),
                    parent,
                    name: "image_generation".into(),
                    input: json!({}),
                    call,
                    state: ToolState::Running,
                    activity_label: Some("Generating image".into()),
                }]
            }
            "subAgentActivity" => self.translate_subagent_activity(item, false),
            "collabAgentToolCall" => self.translate_collab_started(item, parent),
            "contextCompaction" => vec![AgentEvent::Working(Activity::Compacting)],
            _ => Vec::new(),
        }
    }

    fn translate_item_completed(
        &mut self,
        item: &Value,
        thread_id: Option<&str>,
    ) -> Vec<AgentEvent> {
        let kind = item["type"].as_str().unwrap_or_default();
        let id = item["id"].as_str().unwrap_or_default();
        if kind.is_empty() || id.is_empty() {
            return Vec::new();
        }
        if !self.completed_items.insert(id.to_string()) {
            return Vec::new();
        }

        let parent = self.parent_for_thread(thread_id);
        let is_child = thread_id.is_some() && !self.is_main_thread(thread_id);
        if is_child && parent.is_none() {
            return Vec::new();
        }

        match kind {
            "userMessage" => {
                let (text, images) = parse_user_message_content(&item["content"]);
                self.note_user_prompt(&text);
                if self.replaying && !self.started_items.contains(id) {
                    let at = item["startedAtMs"]
                        .as_i64()
                        .or_else(|| item["completedAtMs"].as_i64())
                        .and_then(unix_ms_to_system_time);
                    vec![AgentEvent::UserReplay {
                        uuid: Some(id.to_string()),
                        text,
                        images,
                        at,
                    }]
                } else {
                    Vec::new()
                }
            }
            "agentMessage" => {
                let was_streamed = self.streamed_text_items.remove(id);
                let mut text = item["text"].as_str().unwrap_or_default().to_string();
                if text.is_empty()
                    && let Some(questions) = item["questions"].as_array()
                {
                    text = format_inline_questions(questions);
                }
                if text.is_empty() && !was_streamed {
                    return Vec::new();
                }
                vec![AgentEvent::TextCommit { text, parent }]
            }
            "plan" => {
                let was_streamed = self.streamed_text_items.remove(id);
                let text = item["text"].as_str().unwrap_or_default().to_string();
                if text.is_empty() && !was_streamed {
                    return Vec::new();
                }
                vec![AgentEvent::TextCommit { text, parent }]
            }
            "reasoning" => {
                let was_streamed = self.streamed_reasoning_items.remove(id);
                let text = extract_reasoning_text(item);
                if text.is_empty() {
                    if was_streamed {
                        vec![AgentEvent::FinishStreaming]
                    } else {
                        Vec::new()
                    }
                } else {
                    vec![AgentEvent::ThinkingCommit { text, parent }]
                }
            }
            "commandExecution" => {
                let mut events = Vec::new();
                if !self.started_items.contains(id) {
                    events.extend(self.translate_item_started(item, thread_id));
                }
                let buffered = self.command_outputs.remove(id).unwrap_or_default();
                let output = item["aggregatedOutput"]
                    .as_str()
                    .map(str::to_string)
                    .unwrap_or(buffered);
                let exit_code = item["exitCode"].as_i64();
                let status_str = item["status"].as_str().unwrap_or("completed");
                let state = match status_str {
                    "declined" => ToolState::Denied,
                    "interrupted" | "cancelled" => ToolState::Interrupted,
                    "failed" => ToolState::Failed,
                    _ if exit_code.is_some_and(|c| c != 0) => ToolState::Failed,
                    _ => ToolState::Done,
                };
                let is_error = matches!(state, ToolState::Failed);
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id: id.to_string(),
                    state: Some(state),
                    input: None,
                    call: None,
                    result: Some(ToolResult {
                        text: output,
                        is_error,
                        images: Vec::new(),
                        // An approved command's file changes (`put_command_changes`): the turn's
                        // «Done» card lists them and its rollback restores them.
                        diffs: self.command_changes.remove(id).unwrap_or_default(),
                        structured: exit_code.map(|code| json!({ "exitCode": code })),
                    }),
                    task: None,
                });
                events
            }
            "fileChange" => {
                let mut events = Vec::new();
                if !self.started_items.contains(id) {
                    events.extend(self.translate_item_started(item, thread_id));
                }
                let tracked = self.file_changes.remove(id);
                let mut changes = parse_file_changes(&item["changes"]);
                if changes.is_empty()
                    && let Some(ref prev) = tracked
                {
                    changes = prev.changes.clone();
                }
                let pre_snapshots = tracked.map(|t| t.pre_snapshots).unwrap_or_default();

                let status_str = item["status"].as_str().unwrap_or("completed");
                let state = match status_str {
                    "completed" => ToolState::Done,
                    "declined" => ToolState::Denied,
                    "interrupted" | "cancelled" => ToolState::Interrupted,
                    _ => ToolState::Failed,
                };
                // Record FileDiffs ONLY for completed success (`PROTOCOL.md`): declined items
                // still carry their proposed patches.
                let diffs = if self.replaying {
                    self.history_diffs.remove(id).unwrap_or_default()
                } else if state == ToolState::Done {
                    reconstruct_file_diffs(&changes, &pre_snapshots)
                } else {
                    Vec::new()
                };
                let (_, call, _, _) = describe_file_changes(&changes);
                let summary_text = summarize_file_changes(&changes, state, self.cwd.as_deref());
                // One file's patch draws as the edit card's diff, as Claude's edits do.
                let structured = match changes.as_slice() {
                    [single] if state == ToolState::Done => structured_patch(single),
                    _ => None,
                };
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id: id.to_string(),
                    state: Some(state),
                    input: None,
                    call: Some(call),
                    result: Some(ToolResult {
                        text: summary_text,
                        is_error: matches!(state, ToolState::Failed),
                        images: Vec::new(),
                        diffs,
                        structured,
                    }),
                    task: None,
                });
                events
            }
            "mcpToolCall" => {
                let mut events = Vec::new();
                if !self.started_items.contains(id) {
                    events.extend(self.translate_item_started(item, thread_id));
                }
                let status_str = item["status"].as_str().unwrap_or("completed");
                let error_text = item["error"]["message"]
                    .as_str()
                    .or_else(|| item["error"].as_str())
                    .map(str::to_string);
                let (mut text, images) = extract_mcp_content(&item["result"]["content"]);
                if text.is_empty()
                    && let Some(ref err) = error_text
                {
                    text = err.clone();
                }
                let is_error = status_str == "failed"
                    || error_text.is_some()
                    || item["result"]["isError"].as_bool() == Some(true);
                let state = match status_str {
                    "declined" => ToolState::Denied,
                    "interrupted" | "cancelled" => ToolState::Interrupted,
                    _ if is_error => ToolState::Failed,
                    _ => ToolState::Done,
                };
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id: id.to_string(),
                    state: Some(state),
                    input: None,
                    call: None,
                    result: Some(ToolResult {
                        text,
                        is_error,
                        images,
                        diffs: Vec::new(),
                        structured: item["result"]
                            .get("structuredContent")
                            .filter(|v| !v.is_null())
                            .cloned(),
                    }),
                    task: None,
                });
                events
            }
            "dynamicToolCall" => {
                let mut events = Vec::new();
                if !self.started_items.contains(id) {
                    events.extend(self.translate_item_started(item, thread_id));
                }
                let (text, images) = extract_dynamic_content(&item["contentItems"]);
                let success = item["success"].as_bool().unwrap_or(true);
                let status_str = item["status"].as_str().unwrap_or("completed");
                let state = match status_str {
                    "declined" => ToolState::Denied,
                    "interrupted" | "cancelled" => ToolState::Interrupted,
                    "failed" => ToolState::Failed,
                    _ if !success => ToolState::Failed,
                    _ => ToolState::Done,
                };
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id: id.to_string(),
                    state: Some(state),
                    input: None,
                    call: None,
                    result: Some(ToolResult {
                        text,
                        is_error: matches!(state, ToolState::Failed),
                        images,
                        diffs: Vec::new(),
                        structured: None,
                    }),
                    task: None,
                });
                events
            }
            "webSearch" => {
                let mut events = Vec::new();
                if !self.started_items.contains(id) {
                    events.extend(self.translate_item_started(item, thread_id));
                }
                let query = item["query"].as_str().unwrap_or_default();
                let count = item["results"].as_array().map_or(0, Vec::len);
                let text = if count > 0 {
                    format!("{count} results for {query}")
                } else {
                    query.to_string()
                };
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id: id.to_string(),
                    state: Some(ToolState::Done),
                    input: None,
                    call: None,
                    result: Some(ToolResult {
                        text,
                        is_error: false,
                        images: Vec::new(),
                        diffs: Vec::new(),
                        structured: None,
                    }),
                    task: None,
                });
                events
            }
            "imageView" => {
                let mut events = Vec::new();
                if !self.started_items.contains(id) {
                    events.extend(self.translate_item_started(item, thread_id));
                }
                let path = item["path"].as_str().unwrap_or_default().to_string();
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id: id.to_string(),
                    state: Some(ToolState::Done),
                    input: None,
                    call: None,
                    result: Some(ToolResult {
                        text: path,
                        is_error: false,
                        images: Vec::new(),
                        diffs: Vec::new(),
                        structured: None,
                    }),
                    task: None,
                });
                events
            }
            "imageGeneration" => {
                let mut events = Vec::new();
                if !self.started_items.contains(id) {
                    events.extend(self.translate_item_started(item, thread_id));
                }
                let call = build_image_generation_call(item, &self.last_user_prompt);
                let status_str = item["status"].as_str().unwrap_or("completed");
                let failure_msg = item["failure"]["message"]
                    .as_str()
                    .or_else(|| item["failure"].as_str())
                    .map(str::to_string);
                let images =
                    extract_generated_images(item, self.generated_image_file(item, thread_id));
                let failed = status_str == "failed" || failure_msg.is_some();
                let state = match status_str {
                    "interrupted" | "cancelled" => ToolState::Interrupted,
                    _ if failed => ToolState::Failed,
                    _ => ToolState::Done,
                };
                let text = if let Some(err) = failure_msg {
                    err
                } else if images.is_empty() && item.get("fileId").is_some_and(|v| !v.is_null()) {
                    // The revised prompt already lives on the call. Keep the status localizable.
                    "Image data unavailable (remote file reference).".to_string()
                } else if let Some(revised) =
                    item["revisedPrompt"].as_str().filter(|s| !s.is_empty())
                {
                    revised.to_string()
                } else {
                    String::new()
                };
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id: id.to_string(),
                    state: Some(state),
                    input: None,
                    call: Some(call),
                    result: Some(ToolResult {
                        text,
                        is_error: failed,
                        images,
                        diffs: Vec::new(),
                        structured: None,
                    }),
                    task: None,
                });
                events
            }
            "subAgentActivity" => self.translate_subagent_activity(item, true),
            "collabAgentToolCall" => self.translate_collab_completed(item, thread_id),
            "contextCompaction" => vec![AgentEvent::Notice(Notice::Compacted {
                trigger: "auto".into(),
                pre_tokens: None,
                post_tokens: None,
            })],
            _ => Vec::new(),
        }
    }

    fn translate_subagent_activity(
        &mut self,
        item: &Value,
        completed_event: bool,
    ) -> Vec<AgentEvent> {
        let Some(agent_thread_id) = item["agentThreadId"].as_str().filter(|s| !s.is_empty()) else {
            return Vec::new();
        };
        let kind = item["kind"].as_str().unwrap_or_default();
        let agent_path = item["agentPath"]
            .as_str()
            .filter(|s| !s.is_empty())
            .unwrap_or("subagent");
        let label = agent_path
            .rsplit('/')
            .find(|seg| !seg.is_empty())
            .unwrap_or(agent_path)
            .to_string();
        let model = item["model"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        // Correlate `subAgentActivity` started/completed by `agentThreadId`, since the items have
        // different IDs (`PROTOCOL.md`).
        let tool_use_id = self
            .subagent_tools
            .entry(agent_thread_id.to_string())
            .or_insert_with(|| format!("subagent-{agent_thread_id}"))
            .clone();

        match kind {
            "started" => {
                if self.started_items.insert(tool_use_id.clone()) {
                    vec![AgentEvent::ToolStart {
                        tool_use_id,
                        parent: None,
                        name: "Subagent".into(),
                        input: json!({
                            "agentThreadId": agent_thread_id,
                            "agentPath": agent_path,
                        }),
                        call: ToolCall::Subagent {
                            description: label.clone(),
                            subagent_type: model,
                            prompt: String::new(),
                            background: false,
                        },
                        state: ToolState::Running,
                        activity_label: Some(format!("Subagent {label}")),
                    }]
                } else {
                    Vec::new()
                }
            }
            "completed" | "failed" | "cancelled" | "interrupted" => {
                // Only emit the terminal update once (on `item/completed`, or on `item/started` if
                // replaying without a separate completed event).
                if !completed_event {
                    return Vec::new();
                }
                let mut events = Vec::new();
                if self.started_items.insert(tool_use_id.clone()) {
                    events.push(AgentEvent::ToolStart {
                        tool_use_id: tool_use_id.clone(),
                        parent: None,
                        name: "Subagent".into(),
                        input: json!({
                            "agentThreadId": agent_thread_id,
                            "agentPath": agent_path,
                        }),
                        call: ToolCall::Subagent {
                            description: label.clone(),
                            subagent_type: model,
                            prompt: String::new(),
                            background: false,
                        },
                        state: ToolState::Running,
                        activity_label: None,
                    });
                }
                let state = match kind {
                    "completed" => ToolState::Done,
                    "failed" => ToolState::Failed,
                    _ => ToolState::Interrupted,
                };
                events.push(AgentEvent::ToolUpdate {
                    tool_use_id,
                    state: Some(state),
                    input: None,
                    call: None,
                    result: Some(ToolResult {
                        text: String::new(),
                        is_error: matches!(state, ToolState::Failed),
                        images: Vec::new(),
                        diffs: Vec::new(),
                        structured: None,
                    }),
                    task: Some(TaskProgress {
                        description: Some(label),
                        status: Some(kind.to_string()),
                        ..TaskProgress::default()
                    }),
                });
                events
            }
            _ => Vec::new(),
        }
    }

    fn translate_collab_started(
        &mut self,
        item: &Value,
        parent: Option<String>,
    ) -> Vec<AgentEvent> {
        let id = item["id"].as_str().unwrap_or_default();
        let tool = item["tool"].as_str().unwrap_or("collab");
        let prompt = item["prompt"].as_str().unwrap_or_default().to_string();
        let model = item["model"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        self.started_items.insert(id.to_string());
        let (call, label) = if tool == "spawnAgent" {
            let desc = if prompt.is_empty() {
                "Spawn subagent".to_string()
            } else {
                truncate_chars(&prompt, 60)
            };
            (
                ToolCall::Subagent {
                    description: desc.clone(),
                    subagent_type: model,
                    prompt,
                    background: false,
                },
                desc,
            )
        } else {
            let title = match tool {
                "wait" => "Wait for subagents".to_string(),
                "sendInput" => "Message subagent".to_string(),
                "closeAgent" => "Close subagent".to_string(),
                other => format!("Subagent: {other}"),
            };
            (
                ToolCall::Other {
                    title: title.clone(),
                },
                title,
            )
        };
        vec![AgentEvent::ToolStart {
            tool_use_id: id.to_string(),
            parent,
            name: format!("collab_{tool}"),
            input: item.clone(),
            call,
            state: ToolState::Running,
            activity_label: Some(label),
        }]
    }

    fn translate_collab_completed(
        &mut self,
        item: &Value,
        thread_id: Option<&str>,
    ) -> Vec<AgentEvent> {
        let id = item["id"].as_str().unwrap_or_default();
        let mut events = Vec::new();
        if !self.started_items.contains(id) {
            let parent = self.parent_for_thread(thread_id);
            events.extend(self.translate_collab_started(item, parent));
        }
        let status_str = item["status"].as_str().unwrap_or("completed");
        let state = match status_str {
            "completed" => ToolState::Done,
            "failed" => ToolState::Failed,
            "interrupted" | "cancelled" => ToolState::Interrupted,
            _ => ToolState::Done,
        };
        let summary = item["agentsStates"]
            .as_object()
            .map(|states| {
                states
                    .values()
                    .filter_map(|v| v["message"].as_str())
                    .collect::<Vec<_>>()
                    .join("\n")
            })
            .unwrap_or_default();
        events.push(AgentEvent::ToolUpdate {
            tool_use_id: id.to_string(),
            state: Some(state),
            input: None,
            call: None,
            result: Some(ToolResult {
                text: summary,
                is_error: matches!(state, ToolState::Failed),
                images: Vec::new(),
                diffs: Vec::new(),
                structured: None,
            }),
            task: None,
        });
        events
    }

    fn translate_patch_updated(&mut self, params: &Value) -> Vec<AgentEvent> {
        let item_id = params["itemId"].as_str().unwrap_or_default();
        if item_id.is_empty() {
            return Vec::new();
        }
        let changes = parse_file_changes(&params["changes"]);
        if changes.is_empty() {
            return Vec::new();
        }
        let (_, call, input, _) = describe_file_changes(&changes);
        if let Some(tracked) = self.file_changes.get_mut(item_id) {
            if !self.replaying {
                for (path, text) in snapshot_before(&changes) {
                    tracked.pre_snapshots.entry(path).or_insert(text);
                }
            }
            tracked.changes = changes;
        } else {
            let pre_snapshots = if self.replaying {
                HashMap::new()
            } else {
                snapshot_before(&changes)
            };
            self.file_changes.insert(
                item_id.to_string(),
                TrackedFileChange {
                    changes,
                    pre_snapshots,
                },
            );
        }
        vec![AgentEvent::ToolUpdate {
            tool_use_id: item_id.to_string(),
            state: None,
            input: Some(input),
            call: Some(call),
            result: None,
            task: None,
        }]
    }

    fn translate_token_usage(&self, params: &Value) -> Option<AgentEvent> {
        let usage = params.get("tokenUsage").filter(|v| v.is_object())?;
        let max = usage["modelContextWindow"].as_u64()?;
        if max == 0 {
            return None;
        }
        let last = usage
            .get("last")
            .filter(|v| v.is_object())
            .or_else(|| usage.get("total").filter(|v| v.is_object()))?;
        let used = last["totalTokens"].as_u64().unwrap_or_else(|| {
            last["inputTokens"].as_u64().unwrap_or(0) + last["outputTokens"].as_u64().unwrap_or(0)
        });
        Some(AgentEvent::ContextUpdated(ContextUsage { used, max }))
    }

    fn translate_settings_updated(&self, params: &Value) -> Vec<AgentEvent> {
        let settings = &params["threadSettings"];
        let model = settings["model"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let effort = settings["effort"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        if model.is_none() && effort.is_none() {
            return Vec::new();
        }
        vec![AgentEvent::ConfigUpdated {
            models: None,
            modes: None,
            efforts: None,
            current_model: model,
            current_mode: None,
            current_effort: effort,
        }]
    }

    fn translate_turn_plan(&self, params: &Value) -> Vec<AgentEvent> {
        let Some(steps) = params["plan"].as_array() else {
            return Vec::new();
        };
        let tasks: Vec<TaskItem> = steps
            .iter()
            .enumerate()
            .filter_map(|(idx, step)| {
                let subject = step["step"].as_str()?.trim().to_string();
                if subject.is_empty() {
                    return None;
                }
                let status = match step["status"].as_str().unwrap_or("pending") {
                    "inProgress" | "in_progress" => TaskStatus::InProgress,
                    "completed" | "done" => TaskStatus::Completed,
                    _ => TaskStatus::Pending,
                };
                Some(TaskItem {
                    id: format!("plan-{}", idx + 1),
                    subject,
                    active_form: None,
                    status,
                })
            })
            .collect();
        vec![AgentEvent::TasksUpdated(tasks)]
    }

    fn translate_server_request_resolved(&mut self, params: &Value) -> Vec<AgentEvent> {
        let Some(target_id) = params.get("requestId") else {
            return Vec::new();
        };
        if let Some(request_id) = self
            .pending_requests
            .iter()
            .find(|(_, req)| req.rpc_id() == target_id)
            .map(|(k, _)| k.clone())
        {
            self.pending_requests.remove(&request_id);
            return vec![AgentEvent::PendingResolved {
                request_id,
                interrupted: false,
            }];
        }
        if let Some(request_id) = self
            .answered_requests
            .iter()
            .find(|(_, rpc_id)| *rpc_id == target_id)
            .map(|(k, _)| k.clone())
        {
            self.answered_requests.remove(&request_id);
            return vec![AgentEvent::PendingResolved {
                request_id,
                interrupted: false,
            }];
        }
        Vec::new()
    }

    fn translate_error_notification(&mut self, params: &Value) -> Vec<AgentEvent> {
        let will_retry = params["willRetry"].as_bool().unwrap_or(false);
        let err = &params["error"];
        let message = err["message"].as_str().unwrap_or("Codex error").to_string();
        let details = err["additionalDetails"].as_str().filter(|s| !s.is_empty());
        let text = match details {
            Some(extra) if !message.contains(extra) => format!("{message}: {extra}"),
            _ => message,
        };
        if will_retry {
            self.retry_attempt = self.retry_attempt.saturating_add(1);
            let (attempt, max) = parse_retry_counts(&text).unwrap_or((self.retry_attempt, 5));
            vec![
                AgentEvent::Working(Activity::Retrying { attempt, max }),
                AgentEvent::Notice(Notice::Retrying {
                    attempt,
                    max,
                    error: Some(text),
                }),
            ]
        } else {
            vec![AgentEvent::Notice(Notice::Error {
                kind: "codex_error".into(),
                text,
            })]
        }
    }

    fn translate_turn_completed(&mut self, params: &Value) -> Vec<AgentEvent> {
        let thread_id = params["threadId"].as_str();
        if !self.is_main_thread(thread_id) {
            return Vec::new();
        }
        let turn = &params["turn"];
        let mut events = Vec::new();

        // Process any items repeated in `turn.items` that weren't already finalized by
        // `item/completed` (`PROTOCOL.md`: deduplicate by item ID).
        for item in turn["items"].as_array().into_iter().flatten() {
            events.extend(self.translate_item_completed(item, thread_id));
        }

        let status = turn["status"].as_str().unwrap_or("completed");
        let duration = turn["durationMs"]
            .as_u64()
            .map(Duration::from_millis)
            .or_else(|| self.turn_started_at.map(|since| since.elapsed()))
            .unwrap_or(Duration::ZERO);
        self.active_turn_id = None;
        self.turn_started_at = None;
        self.retry_attempt = 0;

        events.extend(self.clear_pending(status == "interrupted"));

        if status == "interrupted" {
            events.push(AgentEvent::Interrupted);
        }
        events.push(turn_finished(turn, status, duration));
        events.push(AgentEvent::Idle);
        events
    }

    // --- Internal server request translators ---

    fn translate_file_change_approval(&mut self, id: Value, params: &Value) -> RequestAction {
        if self.bypass_permissions || self.auto_approve_edits {
            return RequestAction::AutoRespond {
                rpc_id: id,
                result: json!({ "decision": "accept" }),
            };
        }
        let item_id = params["itemId"].as_str().unwrap_or_default().to_string();
        let reason = params["reason"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let grant_root = params["grantRoot"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let changes = self
            .file_changes
            .get(&item_id)
            .map(|t| t.changes.clone())
            .unwrap_or_default();

        let (tool, display_name, kind, description, input) = match changes.as_slice() {
            [single] => {
                let proposal = build_edit_proposal(single);
                let tool = if matches!(single.kind, FileChangeKind::Add) {
                    "Write"
                } else {
                    "Edit"
                };
                let display = single
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_else(|| single.path.display().to_string());
                (
                    tool.to_string(),
                    display,
                    PendingKind::Edit(proposal),
                    None,
                    json!({ "file_path": single.path.to_string_lossy() }),
                )
            }
            many => {
                let paths: Vec<String> = many
                    .iter()
                    .map(|c| c.path.to_string_lossy().into_owned())
                    .collect();
                let desc = if paths.is_empty() {
                    None
                } else {
                    Some(paths.join("\n"))
                };
                (
                    "Edit".to_string(),
                    format!("Edit {} files", paths.len().max(1)),
                    PendingKind::Tool,
                    desc,
                    json!({ "paths": paths }),
                )
            }
        };

        let mut options = HashMap::new();
        options.insert("accept".into(), json!("accept"));
        options.insert("acceptForSession".into(), json!("acceptForSession"));
        options.insert("decline".into(), json!("decline"));
        options.insert("cancel".into(), json!("cancel"));

        let permission_options = vec![
            PermissionOption {
                option_id: "accept".into(),
                name: "Allow".into(),
                kind: PermissionOptionKind::AllowOnce,
            },
            PermissionOption {
                option_id: "acceptForSession".into(),
                name: "Allow for session".into(),
                kind: PermissionOptionKind::AllowAlways,
            },
            PermissionOption {
                option_id: "decline".into(),
                name: "Deny".into(),
                kind: PermissionOptionKind::RejectOnce,
            },
        ];

        let req_id = self.next_request_id("edit");
        self.pending_requests.insert(
            req_id.clone(),
            PendingCodexRequest::FileChangeApproval {
                rpc_id: id,
                options,
            },
        );
        RequestAction::EmitEvents(vec![AgentEvent::PendingRequest(Pending {
            id: req_id,
            tool_use_id: item_id,
            tool,
            display_name,
            description,
            input,
            kind,
            suggestions: Vec::new(),
            permission_options,
            blocked_path: grant_root,
            reason,
            default_to_no: false,
            suppress_always_allow: false,
            // «Subagent» on the card only for a request from a child thread.
            from_agent: !self.is_main_thread(params["threadId"].as_str()),
        })])
    }

    fn translate_command_approval(&mut self, id: Value, params: &Value) -> RequestAction {
        let available = params["availableDecisions"].as_array();
        if self.bypass_permissions {
            let decision = pick_accept_decision(available);
            return RequestAction::AutoRespond {
                rpc_id: id,
                result: json!({ "decision": decision }),
            };
        }

        let item_id = params["itemId"].as_str().unwrap_or_default().to_string();
        let command = display_command(params["command"].as_str().unwrap_or_default());
        let cwd = params["cwd"].as_str().unwrap_or_default().to_string();
        let reason = params["reason"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);

        let (permission_options, options_map, has_cancel) = build_command_options(available);

        let req_id = self.next_request_id("cmd");
        self.pending_requests.insert(
            req_id.clone(),
            PendingCodexRequest::CommandApproval {
                rpc_id: id,
                options: options_map,
                has_cancel,
            },
        );
        RequestAction::EmitEvents(vec![AgentEvent::PendingRequest(Pending {
            id: req_id,
            tool_use_id: item_id,
            tool: "Bash".into(),
            display_name: command_activity_label(&command),
            // The folder only when it isn't the project's (a notification shows it after the command).
            description: (!cwd.is_empty() && self.cwd.as_deref() != Some(Path::new(&cwd)))
                .then_some(cwd.clone()),
            input: json!({ "command": command, "cwd": cwd }),
            kind: PendingKind::Tool,
            suggestions: Vec::new(),
            permission_options,
            blocked_path: None,
            reason,
            default_to_no: false,
            suppress_always_allow: false,
            // «Subagent» on the card only for a request from a child thread.
            from_agent: !self.is_main_thread(params["threadId"].as_str()),
        })])
    }

    fn translate_permissions_approval(&mut self, id: Value, params: &Value) -> RequestAction {
        let requested_permissions = params
            .get("permissions")
            .cloned()
            .unwrap_or_else(|| json!({}));
        if self.bypass_permissions {
            return RequestAction::AutoRespond {
                rpc_id: id,
                result: json!({
                    "permissions": requested_permissions,
                    "scope": "turn",
                }),
            };
        }

        let item_id = params["itemId"].as_str().unwrap_or_default().to_string();
        let reason = params["reason"]
            .as_str()
            .filter(|s| !s.is_empty())
            .map(str::to_string);
        let summary = describe_requested_permissions(&requested_permissions);
        let req_id = self.next_request_id("perm");
        self.pending_requests.insert(
            req_id.clone(),
            PendingCodexRequest::PermissionsApproval {
                rpc_id: id,
                requested_permissions: requested_permissions.clone(),
            },
        );
        RequestAction::EmitEvents(vec![AgentEvent::PendingRequest(Pending {
            id: req_id,
            tool_use_id: item_id,
            tool: "Permissions".into(),
            display_name: "Additional permissions".into(),
            description: (!summary.is_empty()).then_some(summary),
            input: requested_permissions,
            kind: PendingKind::Tool,
            suggestions: Vec::new(),
            permission_options: vec![
                PermissionOption {
                    option_id: "allow".into(),
                    name: "Allow for this turn".into(),
                    kind: PermissionOptionKind::AllowOnce,
                },
                PermissionOption {
                    option_id: "deny".into(),
                    name: "Deny".into(),
                    kind: PermissionOptionKind::RejectOnce,
                },
            ],
            blocked_path: None,
            reason,
            default_to_no: true,
            suppress_always_allow: true,
            // «Subagent» on the card only for a request from a child thread.
            from_agent: !self.is_main_thread(params["threadId"].as_str()),
        })])
    }

    fn translate_user_input_request(&mut self, id: Value, params: &Value) -> RequestAction {
        let item_id = params["itemId"].as_str().unwrap_or_default().to_string();
        let mut questions = Vec::new();
        let mut question_keys = Vec::new();

        for q in params["questions"].as_array().into_iter().flatten() {
            let qid = q["id"].as_str().unwrap_or_default().to_string();
            let text = q["question"].as_str().unwrap_or_default().to_string();
            if qid.is_empty() && text.is_empty() {
                continue;
            }
            let header = q["header"].as_str().unwrap_or_default().to_string();
            let options: Vec<QuestionOption> = q["options"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|opt| {
                    let label = opt["label"].as_str()?.to_string();
                    let description = opt["description"].as_str().unwrap_or_default().to_string();
                    Some(QuestionOption {
                        value: label.clone(),
                        label,
                        description,
                        preview: None,
                    })
                })
                .collect();
            let key_id = if qid.is_empty() { text.clone() } else { qid };
            question_keys.push((text.clone(), key_id));
            questions.push(Question {
                question: text,
                header,
                options,
                multi_select: false,
            });
        }

        if questions.is_empty() {
            return RequestAction::AutoRespond {
                rpc_id: id,
                result: json!({ "answers": {} }),
            };
        }

        let req_id = self.next_request_id("ask");
        self.pending_requests.insert(
            req_id.clone(),
            PendingCodexRequest::UserInput {
                rpc_id: id,
                questions: question_keys,
            },
        );
        RequestAction::EmitEvents(vec![AgentEvent::PendingRequest(Pending {
            id: req_id,
            tool_use_id: item_id,
            tool: "AskUserQuestion".into(),
            display_name: "Question".into(),
            description: None,
            input: params.clone(),
            kind: PendingKind::Questions(questions),
            suggestions: Vec::new(),
            permission_options: Vec::new(),
            blocked_path: None,
            reason: None,
            default_to_no: false,
            suppress_always_allow: true,
            // «Subagent» on the card only for a request from a child thread.
            from_agent: !self.is_main_thread(params["threadId"].as_str()),
        })])
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imagegen_skill_read_is_a_skill_step() {
        let mut translator = CodexTranslator::new();
        let params = json!({
            "item": {
                "type": "commandExecution", "id": "command-1",
                "command": "/bin/zsh -lc 'cat ~/.codex/skills/.system/imagegen/SKILL.md'"
            }
        });
        let events = translator.translate_notification("item/started", &params);
        assert!(matches!(events.as_slice(), [AgentEvent::ToolStart {
            call: ToolCall::Skill { name }, ..
        }] if name == "imagegen"));
        assert!(!reads_imagegen_skill(
            "cat ~/.codex/skills/.system/imagegen/SKILL.md > copy.md"
        ));
    }

    use flux_agent::{AgentId, EntryKind, Session};

    #[test]
    fn vision_trace_streams_deduplicates_and_updates_context() {
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id("00000000-0000-4000-8000-000000000002");
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));

        for line in include_str!("../../../../tests/fixtures/vision.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            let msg = &row["message"];
            let method = msg["method"].as_str().unwrap();
            for ev in tr.translate_notification(method, &msg["params"]) {
                session.apply_event(ev);
            }
        }

        // Agent message was streamed AND repeated in `turn/completed.turn.items`, so it must appear
        // exactly once!
        let texts: Vec<&str> = session
            .entries
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec!["Blue"]);
        assert_eq!(
            session.context,
            Some(ContextUsage {
                used: 12330,
                max: 258400
            })
        );
    }

    #[test]
    fn a_completed_patch_draws_as_a_diff_with_project_relative_names() {
        let thread = "00000000-0000-4000-8000-000000000002";
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id(thread);
        tr.set_cwd("/p");
        let completed = |id: &str, changes: Value| {
            json!({
                "threadId": thread,
                "turnId": "t1",
                "item": { "type": "fileChange", "id": id, "status": "completed", "changes": changes },
            })
        };
        let result = |events: Vec<AgentEvent>| {
            events
                .into_iter()
                .find_map(|ev| match ev {
                    AgentEvent::ToolUpdate {
                        result: Some(result),
                        ..
                    } => Some(result),
                    _ => None,
                })
                .expect("a result")
        };

        // A moved file with a changed line: the card's diff, not «~ /p/…».
        let moved = result(tr.translate_notification(
            "item/completed",
            &completed(
                "fc1",
                json!([{
                    "path": "/p/notes/todo.txt",
                    "kind": { "type": "update", "move_path": "/p/notes/tasks.txt" },
                    "diff": "@@ -1,2 +1,2 @@\n-a\n+b\n c\n\n\nMoved to: /p/notes/tasks.txt",
                }]),
            ),
        ));
        assert_eq!(moved.text, "notes/todo.txt → notes/tasks.txt");
        assert_eq!(
            moved.structured,
            Some(json!({ "type": "update", "structuredPatch": [{
                "oldStart": 1, "oldLines": 2, "newStart": 1, "newLines": 2,
                "lines": ["-a", "+b", " c"],
            }] }))
        );

        // Several files: names for the step's body, no single diff.
        let many = result(tr.translate_notification(
            "item/completed",
            &completed(
                "fc2",
                json!([
                    { "path": "/p/hello.txt", "kind": { "type": "add" }, "diff": "hi\n" },
                    { "path": "/p/old.txt", "kind": { "type": "delete" }, "diff": "x\n" },
                ]),
            ),
        ));
        assert_eq!(many.text, "+ hello.txt\n- old.txt");
        assert_eq!(many.structured, None);
    }

    #[test]
    fn declined_file_change_never_records_file_diffs() {
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id("00000000-0000-4000-8000-000000000002");
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));

        for line in include_str!("../../../../tests/fixtures/denied.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            if row["from"] != "server" {
                continue;
            }
            let msg = &row["message"];
            let method = msg["method"].as_str().unwrap();
            if let Some(id) = msg.get("id") {
                match tr.translate_request(id.clone(), method, &msg["params"]) {
                    RequestAction::EmitEvents(evs) => {
                        for ev in evs {
                            session.apply_event(ev);
                        }
                    }
                    RequestAction::AutoRespond { .. } => panic!("unexpected auto-respond"),
                }
            } else {
                for ev in tr.translate_notification(method, &msg["params"]) {
                    session.apply_event(ev);
                }
            }
        }

        assert!(session.changed_files.is_empty());
        assert!(session.pending.is_empty());
        let file_tool = session
            .tool("exec-00000000-0000-4000-8000-000000000001")
            .unwrap();
        assert_eq!(file_tool.state, ToolState::Denied);
        assert!(file_tool.result.as_ref().unwrap().diffs.is_empty());
    }

    #[test]
    fn generated_image_trace_populates_tool_result_images() {
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id("00000000-0000-4000-8000-000000000002");
        tr.note_user_prompt("Draw a paper boat");
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));

        for line in include_str!("../../../../tests/fixtures/generated.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            let msg = &row["message"];
            for ev in tr.translate_notification(msg["method"].as_str().unwrap(), &msg["params"]) {
                session.apply_event(ev);
            }
        }

        let tool = session
            .tool("exec-00000000-0000-4000-8000-000000000001")
            .unwrap();
        assert_eq!(tool.state, ToolState::Done);
        match &tool.call {
            ToolCall::ImageGeneration {
                prompt,
                revised_prompt,
                saved_path,
            } => {
                assert_eq!(prompt, "Draw a paper boat");
                assert_eq!(
                    revised_prompt.as_deref(),
                    Some("A red paper boat on teal water.")
                );
                assert_eq!(
                    saved_path.as_deref(),
                    Some(std::path::Path::new(
                        "/fixture/home/generated_images/example.png"
                    ))
                );
            }
            other => panic!("expected ImageGeneration, got {other:?}"),
        }
        let result = tool.result.as_ref().unwrap();
        assert_eq!(result.images.len(), 1);
        assert_eq!(result.images[0].media_type, "image/png");
        assert!(result.images[0].data.load().starts_with(b"\x89PNG"));
    }

    #[test]
    fn interactive_question_encodes_expected_answer_payload_and_streams_plan() {
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id("00000000-0000-4000-8000-000000000001");
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));

        let mut encoded_reply = None;
        for line in include_str!("../../../../tests/fixtures/interactive.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            if row["from"] != "server" {
                continue;
            }
            let msg = &row["message"];
            let method = msg["method"].as_str().unwrap();
            if let Some(id) = msg.get("id") {
                if let RequestAction::EmitEvents(evs) =
                    tr.translate_request(id.clone(), method, &msg["params"])
                {
                    for ev in evs {
                        session.apply_event(ev);
                    }
                }
                let pending = session.pending.last().unwrap().clone();
                let PendingKind::Questions(ref qs) = pending.kind else {
                    panic!("expected Questions");
                };
                encoded_reply = tr.encode_answer(
                    &pending.id,
                    &Answer::Answers(vec![(
                        qs[0].question.clone(),
                        qs[0].options[0].label.clone(),
                    )]),
                );
            } else {
                for ev in tr.translate_notification(method, &msg["params"]) {
                    session.apply_event(ev);
                }
            }
        }

        let (rpc_id, payload) = encoded_reply.unwrap();
        assert_eq!(rpc_id, json!(0));
        assert_eq!(
            payload,
            json!({"answers": {"language": {"answers": ["English (Recommended)"]}}})
        );
        assert!(session.pending.is_empty());
        let texts: Vec<&str> = session
            .entries
            .iter()
            .filter_map(|e| match &e.kind {
                EntryKind::Text { text, .. } => Some(text.as_str()),
                _ => None,
            })
            .collect();
        assert_eq!(texts, vec!["**English greeting** — Hello!\n"]);
    }

    #[test]
    fn subagent_trace_correlates_started_and_completed_by_agent_thread_id() {
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id("00000000-0000-4000-8000-000000000003");
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));

        for line in include_str!("../../../../tests/fixtures/subagent.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            let msg = &row["message"];
            for ev in tr.translate_notification(msg["method"].as_str().unwrap(), &msg["params"]) {
                session.apply_event(ev);
            }
        }

        let subagent = session
            .tool("subagent-00000000-0000-4000-8000-000000000002")
            .unwrap();
        assert_eq!(subagent.state, ToolState::Done);
        let wait = session
            .tool("00000000-0000-4000-8000-000000000005")
            .unwrap();
        assert_eq!(wait.state, ToolState::Done);
    }

    #[test]
    fn a_file_id_image_shows_the_picture_codex_stored_for_the_thread() {
        let home = tempfile::tempdir().unwrap();
        let folder = home.path().join("generated_images").join("t1");
        std::fs::create_dir_all(&folder).unwrap();
        let png = b"\x89PNG\r\n\x1a\nrest-of-a-png".to_vec();
        std::fs::write(folder.join("exec-1.png"), &png).unwrap();

        let mut tr = CodexTranslator::new();
        tr.set_codex_home(Some(home.path().to_path_buf()));
        tr.translate_notification("thread/started", &json!({"thread": {"id": "t1"}}));
        let item = json!({
            "type": "imageGeneration",
            "id": "exec-1",
            "status": "completed",
            "result": "",
            "fileId": "file-remote-1",
            "revisedPrompt": "A paper boat"
        });
        let events =
            tr.translate_notification("item/completed", &json!({"threadId": "t1", "item": item}));
        let result = events
            .iter()
            .find_map(|event| match event {
                AgentEvent::ToolUpdate {
                    result: Some(result),
                    ..
                } => Some(result.clone()),
                _ => None,
            })
            .unwrap();
        assert_eq!(result.images.len(), 1);
        assert_eq!(result.images[0].data.to_vec(), png);
        assert_eq!(result.text, "A paper boat");

        // An id that would lead out of the images folder is never followed.
        assert!(
            tr.generated_image_file(&json!({"id": "../../secret"}), Some("t1"))
                .is_none()
        );
    }

    #[test]
    fn a_reasoning_item_without_summary_marks_the_turn_as_thinking() {
        let mut tr = CodexTranslator::new();
        tr.translate_notification("thread/started", &json!({"thread": {"id": "t1"}}));
        let started = tr.translate_notification(
            "item/started",
            &json!({
                "threadId": "t1",
                "item": {"type": "reasoning", "id": "rs_1", "summary": [], "content": []}
            }),
        );
        assert_eq!(
            started,
            vec![AgentEvent::Working(Activity::Thinking { tokens: 0 })]
        );
        let completed = tr.translate_notification(
            "item/completed",
            &json!({
                "threadId": "t1",
                "item": {"type": "reasoning", "id": "rs_1", "summary": [], "content": []}
            }),
        );
        assert!(completed.is_empty());
    }

    #[test]
    fn retrying_error_is_non_terminal_and_reasoning_without_summary_adds_no_empty_block() {
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id("00000000-0000-4000-8000-000000000001");
        let mut events = Vec::new();
        for line in include_str!("../../../../tests/fixtures/plan.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            if row["from"] != "server" {
                continue;
            }
            let msg = &row["message"];
            if let Some(method) = msg["method"].as_str() {
                events.extend(tr.translate_notification(method, &msg["params"]));
            }
        }
        assert!(events.iter().any(|e| matches!(
            e,
            AgentEvent::Working(Activity::Retrying { attempt: 2, max: 5 })
        )));
        assert!(
            !events
                .iter()
                .any(|e| matches!(e, AgentEvent::TurnFinished(_)))
        );

        // Reasoning item with empty summary/content produces zero events (`PROTOCOL.md`).
        let empty_reasoning = tr.translate_notification(
            "item/completed",
            &json!({
                "threadId": "00000000-0000-4000-8000-000000000001",
                "turnId": "t1",
                "item": {"type": "reasoning", "id": "r1", "summary": [], "content": []}
            }),
        );
        assert!(empty_reasoning.is_empty());
    }

    #[test]
    fn replays_allowed_inline_question_flux_tool_dynamic_tool_history_and_turn_fixtures() {
        // 1. allowed.jsonl: file approval (id=0) + command approval (id=1) -> both Done
        let mut tr = CodexTranslator::new();
        tr.set_main_thread_id("00000000-0000-4000-8000-000000000002");
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));
        for line in include_str!("../../../../tests/fixtures/allowed.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            if row["from"] != "server" {
                continue;
            }
            let msg = &row["message"];
            let method = msg["method"].as_str().unwrap();
            if let Some(id) = msg.get("id") {
                if let RequestAction::EmitEvents(evs) =
                    tr.translate_request(id.clone(), method, &msg["params"])
                {
                    for ev in evs {
                        session.apply_event(ev);
                    }
                }
                let pid = session.pending.last().unwrap().id.clone();
                let (rpc_id, res) = tr
                    .encode_answer(&pid, &Answer::Allow { remember: vec![] })
                    .unwrap();
                assert_eq!(&rpc_id, id);
                assert_eq!(res, json!({"decision": "accept"}));
            } else {
                for ev in tr.translate_notification(method, &msg["params"]) {
                    session.apply_event(ev);
                }
            }
        }
        assert!(session.pending.is_empty());
        assert_eq!(
            session
                .tool("exec-00000000-0000-4000-8000-000000000001")
                .unwrap()
                .state,
            ToolState::Done
        );
        assert_eq!(
            session
                .tool("exec-00000000-0000-4000-8000-000000000004")
                .unwrap()
                .result
                .as_ref()
                .unwrap()
                .text,
            "flux-approval"
        );

        // 2. inline-question.jsonl: async agentMessage with questions (no blocking request)
        let mut tr = CodexTranslator::new();
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));
        for line in include_str!("../../../../tests/fixtures/inline-question.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            let msg = &row["message"];
            for ev in tr.translate_notification(msg["method"].as_str().unwrap(), &msg["params"]) {
                session.apply_event(ev);
            }
        }
        assert!(session.pending.is_empty());
        assert!(session.entries.iter().any(|e| matches!(
            &e.kind,
            EntryKind::Text { text, .. } if text.contains("English") && text.contains("Spanish")
        )));

        // 3. flux-tool.jsonl and dynamic-tool.jsonl (each trace stands alone with masked IDs)
        for (trace, expected_name, expected_text) in [
            (
                include_str!("../../../../tests/fixtures/flux-tool.jsonl"),
                "mcp_flux_list_scratch",
                "add.txt, edit.txt, new.txt",
            ),
            (
                include_str!("../../../../tests/fixtures/dynamic-tool.jsonl"),
                "flux_ping",
                "dyn-ok",
            ),
        ] {
            let mut tr = CodexTranslator::new();
            let mut session =
                Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));
            for line in trace.lines() {
                let row: Value = serde_json::from_str(line).unwrap();
                if row["from"] != "server" {
                    continue;
                }
                let msg = &row["message"];
                if msg.get("id").is_none()
                    && let Some(method) = msg["method"].as_str()
                {
                    for ev in tr.translate_notification(method, &msg["params"]) {
                        session.apply_event(ev);
                    }
                }
            }
            assert!(session.entries.iter().any(|e| matches!(
                &e.kind,
                EntryKind::Tool(t) if t.name == expected_name
                    && t.result.as_ref().is_some_and(|r| r.text == expected_text)
            )));
        }

        // 4. turn.jsonl: interrupted turn emits Notice::Interrupted + Idle
        let mut tr = CodexTranslator::new();
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));
        for line in include_str!("../../../../tests/fixtures/turn.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            if row["from"] != "server" {
                continue;
            }
            let msg = &row["message"];
            if msg.get("id").is_none()
                && let Some(method) = msg["method"].as_str()
            {
                for ev in tr.translate_notification(method, &msg["params"]) {
                    session.apply_event(ev);
                }
            }
        }
        assert!(
            session
                .entries
                .iter()
                .any(|e| matches!(&e.kind, EntryKind::Notice(Notice::Interrupted)))
        );
        assert_eq!(session.status, flux_agent::Status::Idle);

        // 5. history.jsonl: thread/name/updated + commandExecution outputDelta -> completed
        let mut tr = CodexTranslator::new();
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/fixture/project"));
        for line in include_str!("../../../../tests/fixtures/history.jsonl").lines() {
            let row: Value = serde_json::from_str(line).unwrap();
            if row["from"] != "server" {
                continue;
            }
            let msg = &row["message"];
            if msg.get("id").is_none()
                && let Some(method) = msg["method"].as_str()
            {
                for ev in tr.translate_notification(method, &msg["params"]) {
                    session.apply_event(ev);
                }
            }
        }
        assert_eq!(session.info.title.as_deref(), Some("Flux sample"));
        assert_eq!(
            session
                .tool("00000000-0000-4000-8000-000000000003")
                .unwrap()
                .result
                .as_ref()
                .unwrap()
                .text,
            "flux-probe"
        );
    }
}
