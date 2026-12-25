use std::collections::HashMap;

use crate::model::session::{ChangedFile, Entry, EntryId, Pending, SessionInfo, Status, TaskItem};
use crate::types::{BackgroundTask, ContextUsage, ModelOption, RateLimits, SlashCommand};

/// Complete live state of one agent conversation.
#[derive(Debug, Clone)]
pub struct Session {
    pub info: SessionInfo,
    /// Conversation entries, oldest first. Subagent messages live in [`ToolEntry::children`](crate::session::ToolEntry::children).
    pub entries: Vec<Entry>,
    pub status: Status,
    /// Pending user interactions (permissions, edits, questions, plan approval), oldest first.
    pub pending: Vec<Pending>,
    /// Agent task checklist.
    pub tasks: Vec<TaskItem>,
    pub background: Vec<BackgroundTask>,
    pub limits: Option<RateLimits>,
    pub context: Option<ContextUsage>,
    /// Session cost in USD when reported by the agent.
    pub cost_usd: f64,
    pub commands: Vec<SlashCommand>,
    pub models: Vec<ModelOption>,
    /// Files modified by the agent in this session with their text before the first change.
    pub changed_files: Vec<ChangedFile>,
    pub(in crate::model::session) next_id: EntryId,
    /// Active streaming text entry ID, if any.
    pub(in crate::model::session) active_text: Option<EntryId>,
    /// Active streaming thinking entry ID, if any.
    pub(in crate::model::session) active_thinking: Option<EntryId>,
    /// Byte offset inside `active_thinking` where the current streamed thinking block starts
    /// (after any preceding merged thinking blocks and their separator).
    pub(in crate::model::session) thinking_base: usize,
    /// Active streaming tool entry IDs (cut off as `Interrupted` if a turn ends mid-stream).
    pub(in crate::model::session) streaming_tools: Vec<EntryId>,
    /// Background / subagent task ID -> tool call ID (`task_id` lookup for `stop_task`).
    pub(in crate::model::session) task_tools: HashMap<String, String>,
    /// The last entry of the saved conversation read in ([`Session::turn_start`]).
    pub(in crate::model::session) history_end: Option<EntryId>,
}
