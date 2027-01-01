use std::collections::{HashMap, HashSet};
use std::path::PathBuf;
use std::time::Instant;

use flux_agent::FileDiff;
use serde_json::Value;

use crate::model::translate::{PendingCodexRequest, TrackedFileChange, TurnTracker};

/// Stateful translator for one Codex app-server thread.
#[derive(Debug, Default)]
pub struct CodexTranslator {
    pub(in crate::model::translate) main_thread_id: Option<String>,
    /// The session's project: file changes name their files relative to it.
    pub(in crate::model::translate) cwd: Option<PathBuf>,
    pub(in crate::model::translate) active_turn_id: Option<String>,
    pub(in crate::model::translate) turns: TurnTracker,
    pub(in crate::model::translate) turn_started_at: Option<Instant>,
    /// True during offline history replay (`load_session`): emits `UserReplay` for `userMessage`
    /// items and skips taking pre-edit disk snapshots.
    pub(in crate::model::translate) replaying: bool,
    pub(in crate::model::translate) history_diffs: HashMap<String, Vec<FileDiff>>,
    /// Auto-approve `item/fileChange/requestApproval` (Flux `AcceptEdits` mode).
    pub(in crate::model::translate) auto_approve_edits: bool,
    /// Auto-approve all approval requests (Flux `BypassPermissions` mode).
    pub(in crate::model::translate) bypass_permissions: bool,
    /// Flux's tools that need no question of Codex: they only read, or Flux asks the user itself.
    pub(in crate::model::translate) own_tools: HashSet<String>,
    /// Item IDs already emitted via `ToolStart` or streaming start.
    pub(in crate::model::translate) started_items: HashSet<String>,
    /// Item IDs already finalized via `item/completed` (deduplicates items repeated inside
    /// `turn/completed.turn.items`).
    pub(in crate::model::translate) completed_items: HashSet<String>,
    /// Item IDs that received at least one text/plan delta.
    pub(in crate::model::translate) streamed_text_items: HashSet<String>,
    /// Item IDs that received at least one reasoning delta.
    pub(in crate::model::translate) streamed_reasoning_items: HashSet<String>,
    /// Buffered stdout/stderr deltas for running `commandExecution` items.
    pub(in crate::model::translate) command_outputs: HashMap<String, String>,
    /// Tracked `fileChange` items keyed by `item.id` (for approval preview and rollback fallback).
    pub(in crate::model::translate) file_changes: HashMap<String, TrackedFileChange>,
    /// Maps child `agentThreadId` -> parent `ToolCall::Subagent` `tool_use_id`.
    pub(in crate::model::translate) subagent_tools: HashMap<String, String>,
    /// Active server -> client blocking requests keyed by synthetic Flux request ID.
    pub(in crate::model::translate) pending_requests: HashMap<String, PendingCodexRequest>,
    /// Requests already answered via [`Self::encode_answer`] whose `serverRequest/resolved`
    /// notification has not arrived yet, keyed by synthetic Flux request ID.
    pub(in crate::model::translate) answered_requests: HashMap<String, Value>,
    /// Most recent user prompt text (used to label `ToolCall::ImageGeneration`).
    pub(in crate::model::translate) last_user_prompt: String,
    /// Codex's home (`initialize`): where it keeps the images it generates, by thread.
    pub(in crate::model::translate) codex_home: Option<PathBuf>,
    /// Before and expected after images of literal command writes, verified at completion.
    pub(in crate::model::translate) command_changes: HashMap<String, Vec<FileDiff>>,
    /// Retry attempt counter for `Notice::Retrying`.
    pub(in crate::model::translate) retry_attempt: u32,
    /// Monotonic counter for synthetic pending request IDs.
    pub(in crate::model::translate) next_req: u64,
}
