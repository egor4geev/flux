use std::path::PathBuf;
use std::time::SystemTime;

use serde_json::Value;

use crate::{
    Activity, BackgroundTask, ContextUsage, EffortOption, ImageAttachment, MessageLifecycle,
    ModeOption, ModelOption, Notice, Pending, RateLimits, SlashCommand, TaskItem, TaskProgress,
    TaskStatus, ToolCall, ToolResult, ToolState, TurnSummary,
};

/// Protocol-agnostic events streamed from an [`AgentConnection`] to the session model and host.
///
/// [`AgentConnection`]: crate::AgentConnection
#[derive(Debug, Clone, PartialEq)]
pub enum AgentEvent {
    /// Session handshake completed; initial session metadata and option lists are known.
    Ready {
        session_id: Option<String>,
        version: Option<String>,
        account: Option<String>,
        tier: Option<String>,
        models: Vec<ModelOption>,
        modes: Vec<ModeOption>,
        efforts: Vec<EffortOption>,
        current_model: Option<String>,
        current_mode: Option<String>,
        current_effort: Option<String>,
        commands: Vec<SlashCommand>,
    },
    /// Runtime session metadata announced by the agent (e.g. Claude `system/init` on first turn).
    SessionInit {
        session_id: Option<String>,
        model: Option<String>,
        mode: Option<String>,
        effort: Option<String>,
        version: Option<String>,
        tools: Vec<String>,
        terminal_commands: Vec<String>,
        mcp_servers: Vec<(String, String)>,
    },
    /// A new assistant message is starting: any previously open streaming blocks finish.
    MessageStart,
    /// Replayed user message (e.g. during ACP `session/load`).
    UserReplay {
        uuid: Option<String>,
        text: String,
        images: Vec<ImageAttachment>,
        at: Option<SystemTime>,
    },
    /// Lifecycle update for a queued/sent user message.
    UserLifecycle {
        uuid: String,
        state: MessageLifecycle,
    },
    /// Streamed assistant text block started.
    TextStart,
    /// Streamed assistant text chunk.
    TextDelta(String),
    /// Finalized assistant text block (replaces active stream, or appends in `parent`).
    TextCommit {
        text: String,
        parent: Option<String>,
    },
    /// Drops the currently streaming text block (e.g. replaced by an error notice).
    DropStreamedText,
    /// Streamed assistant thinking block started (continues immediately preceding thinking entry).
    ThinkingStart,
    /// Streamed assistant thinking / reasoning chunk.
    ThinkingDelta { text: String, tokens: Option<u64> },
    /// Updated thinking token count for the active thinking block.
    ThinkingTokens(u64),
    /// Finalized assistant thinking block (replaces active stream, or merges into preceding
    /// thinking entry in `parent`).
    ThinkingCommit {
        text: String,
        parent: Option<String>,
    },
    /// Marks any open streaming blocks/tools as finished (e.g. aborted assistant message).
    FinishStreaming,
    /// A tool call started.
    ToolStart {
        tool_use_id: String,
        parent: Option<String>,
        name: String,
        input: Value,
        call: ToolCall,
        state: ToolState,
        activity_label: Option<String>,
    },
    /// Status, input, result, or progress update for an existing tool call.
    ToolUpdate {
        tool_use_id: String,
        state: Option<ToolState>,
        input: Option<Value>,
        call: Option<ToolCall>,
        result: Option<ToolResult>,
        task: Option<TaskProgress>,
    },
    /// Live progress update for a subagent or background tool call (also links `task_id` to
    /// `tool_use_id` for `stop_task`).
    ToolTaskProgress {
        task_id: String,
        tool_use_id: Option<String>,
        progress: TaskProgress,
    },
    /// Blocking interaction waiting for the user (permission, edit, question, plan approval).
    PendingRequest(Pending),
    /// A previously added pending request was cancelled or resolved server-side.
    PendingResolved {
        request_id: String,
        interrupted: bool,
    },
    /// Full replacement of the agent's task checklist.
    TasksUpdated(Vec<TaskItem>),
    /// Incremental addition of one task item.
    TaskCreated(TaskItem),
    /// Incremental update or deletion of one task item.
    TaskUpdated {
        id: String,
        status: Option<TaskStatus>,
        deleted: bool,
        subject: Option<String>,
        active_form: Option<String>,
    },
    /// Full replacement of background tasks.
    BackgroundTasksUpdated(Vec<BackgroundTask>),
    /// Session activity or working state updated.
    Working(Activity),
    /// Waiting for user action (explicit session state transition).
    WaitingForUser,
    /// Updated context window usage.
    ContextUpdated(ContextUsage),
    /// Updated subscription rate limits.
    LimitsUpdated(RateLimits),
    /// Updated session title.
    TitleUpdated(String),
    /// Dynamic update to available or active model / mode / effort configuration.
    ConfigUpdated {
        models: Option<Vec<ModelOption>>,
        modes: Option<Vec<ModeOption>>,
        efforts: Option<Vec<EffortOption>>,
        current_model: Option<String>,
        current_mode: Option<String>,
        current_effort: Option<String>,
    },
    /// Updated list of slash commands and skills.
    CommandsUpdated(Vec<SlashCommand>),
    /// Informational, warning, error, or interruption notice.
    Notice(Notice),
    /// Active turn was interrupted by the user: stops streams, marks running tools interrupted,
    /// appends `Notice::Interrupted`.
    Interrupted,
    /// One turn completed.
    TurnFinished(TurnSummary),
    /// No turns or background tasks remain active.
    Idle,
    /// Agent invoked a Flux or plugin MCP tool; reply via [`AgentConnection::answer_tool`].
    ///
    /// [`AgentConnection::answer_tool`]: crate::AgentConnection::answer_tool
    McpToolCall {
        request_id: String,
        tool: String,
        arguments: Value,
        tool_use_id: Option<String>,
    },
    /// A previously emitted [`AgentEvent::McpToolCall`] was cancelled by the agent.
    McpCallCancelled { request_id: String },
    /// Post-edit hook asking for new LSP diagnostics on `path`; reply via
    /// [`AgentConnection::answer_edit_hook`].
    ///
    /// [`AgentConnection::answer_edit_hook`]: crate::AgentConnection::answer_edit_hook
    EditHook { request_id: String, path: PathBuf },
    /// Underlying agent process exited.
    Exited {
        code: Option<i32>,
        stderr: Vec<String>,
    },
}
