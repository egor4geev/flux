//! The UI-facing conversation model ([`Session`]), decoupled from any specific agent protocol.
//!
//! Built incrementally by [`Session::apply_event`] with no I/O, so every agent backend (Claude's
//! host protocol, ACP / Gemini, or a fake test backend) feeds the exact same chat, console, commit
//! panel, and remote-hub model.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant, SystemTime};

use serde_json::Value;

use crate::edits::EditProposal;
use crate::factory::AgentEvent;
use crate::types::{
    AgentId, BackgroundTask, ContextUsage, EffortOption, ImageAttachment, MessageLifecycle,
    ModeOption, ModeRole, ModelOption, Priority, RateLimits, SlashCommand, UserInput,
};

/// Stable identifier of an entry while the session lives (tracks per-entry UI state such as
/// expanded/collapsed or copied).
pub type EntryId = u64;

/// A `!` command's output shown in the chat: past this size its beginning is trimmed down to the
/// last [`SHELL_SHOWN_KEEP`] bytes after a marker.
const SHELL_SHOWN_LIMIT: usize = 256 * 1024;
const SHELL_SHOWN_KEEP: usize = 192 * 1024;
const SHELL_CUT_MARK: &str = "…\n";

/// Between the texts of consecutive thinking blocks merged into one entry.
const THINKING_SEPARATOR: &str = "\n\n";

/// A saved conversation listed in the session history popup or console.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SavedSession {
    pub agent_id: AgentId,
    pub id: String,
    pub title: String,
    /// First user prompt, when available.
    pub prompt: Option<String>,
    /// Git branch where the session started, when known.
    pub branch: Option<String>,
    pub modified: SystemTime,
    /// Approximate size on disk in bytes, if known.
    pub size: Option<u64>,
    /// Local transcript path, when stored as a single file (e.g. Claude `.jsonl`).
    pub path: Option<PathBuf>,
}

/// Complete live state of one agent conversation.
#[derive(Debug, Clone)]
pub struct Session {
    pub info: SessionInfo,
    /// Conversation entries, oldest first. Subagent messages live in [`ToolEntry::children`].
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
    next_id: EntryId,
    /// Active streaming text entry ID, if any.
    active_text: Option<EntryId>,
    /// Active streaming thinking entry ID, if any.
    active_thinking: Option<EntryId>,
    /// Byte offset inside `active_thinking` where the current streamed thinking block starts
    /// (after any preceding merged thinking blocks and their separator).
    thinking_base: usize,
    /// Active streaming tool entry IDs (cut off as `Interrupted` if a turn ends mid-stream).
    streaming_tools: Vec<EntryId>,
    /// Background / subagent task ID -> tool call ID (`task_id` lookup for `stop_task`).
    task_tools: HashMap<String, String>,
}

/// Session metadata, active configuration, and advertised options.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct SessionInfo {
    pub agent_id: AgentId,
    pub session_id: Option<String>,
    pub title: Option<String>,
    /// Active model ID.
    pub model: Option<String>,
    /// Active mode ID (wire ID from [`SessionInfo::available_modes`]).
    pub mode: String,
    pub available_modes: Vec<ModeOption>,
    /// Active thinking / effort level ID.
    pub effort: Option<String>,
    pub available_efforts: Vec<EffortOption>,
    pub version: Option<String>,
    pub cwd: PathBuf,
    pub tools: Vec<String>,
    /// Commands that only make sense in the terminal CLI.
    pub terminal_commands: Vec<String>,
    pub mcp_servers: Vec<(String, String)>,
    /// Signed-in account email, when reported.
    pub account: Option<String>,
    /// Subscription tier label (e.g. `"Google AI Pro"`), when reported.
    pub tier: Option<String>,
}

impl SessionInfo {
    /// Semantic role of the currently active mode, falling back to [`ModeRole::Default`].
    pub fn current_mode_role(&self) -> ModeRole {
        self.available_modes
            .iter()
            .find(|option| option.id == self.mode)
            .map(|option| option.role)
            .unwrap_or_else(|| match self.mode.as_str() {
                "acceptEdits" | "accept-edits" => ModeRole::AcceptEdits,
                "plan" => ModeRole::Plan,
                "auto" => ModeRole::Auto,
                "dontAsk" => ModeRole::DontAsk,
                "bypassPermissions" => ModeRole::BypassPermissions,
                _ => ModeRole::Default,
            })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Status {
    /// Draft tab before the first message: no backend process or saved conversation yet.
    Draft,
    /// The backend process is starting.
    Starting,
    /// Idle: waiting for the user's next message.
    Idle,
    Working {
        since: Instant,
        activity: Activity,
    },
    /// Blocked on a pending user decision (permission, edit, question, plan approval).
    WaitingForUser,
    /// The backend process exited; sending a message resumes the conversation.
    Exited {
        code: Option<i32>,
    },
}

impl Status {
    pub fn is_working(&self) -> bool {
        matches!(self, Status::Working { .. } | Status::WaitingForUser)
    }
}

/// Current live activity shown in the status line and console badge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Activity {
    Requesting,
    Thinking {
        tokens: u64,
    },
    Responding,
    /// Running a tool: display label (e.g. `"Bash"`, `"Edit"`, `"Reading main.rs"`).
    Tool(String),
    Compacting,
    Retrying {
        attempt: u32,
        max: u32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Entry {
    pub id: EntryId,
    pub kind: EntryKind,
}

#[derive(Debug, Clone, PartialEq)]
pub enum EntryKind {
    User(UserEntry),
    /// Assistant Markdown text.
    Text {
        text: String,
        streaming: bool,
    },
    /// Assistant reasoning / thinking summary.
    Thinking {
        text: String,
        tokens: u64,
        streaming: bool,
        duration: Option<Duration>,
        started: Instant,
    },
    Tool(Box<ToolEntry>),
    Notice(Notice),
    TurnEnd(TurnSummary),
    /// User-invoked `!` shell command.
    Shell(ShellEntry),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShellEntry {
    pub command: String,
    pub output: String,
    pub state: ShellState,
    pub exit_code: Option<i32>,
    pub duration: Option<Duration>,
    pub started: Option<Instant>,
    pub delivered: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellState {
    Running,
    Done,
    Stopped,
    Failed,
}

/// Before/after snapshots of a file for rolling back a turn, one edit, or to a message.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileRestore {
    pub path: PathBuf,
    /// Text before the first edit; `None` if the edit created the file.
    pub before: Option<String>,
    /// Expected text after the last edit, when known.
    pub after: Option<String>,
}

/// Summary of one file changed during a turn (rendered in the "Done" card).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TurnFile {
    pub path: PathBuf,
    pub added: usize,
    pub removed: usize,
    pub created: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UserEntry {
    pub uuid: Option<String>,
    pub text: String,
    pub images: Vec<ImageAttachment>,
    pub queued: bool,
    pub cancelled: bool,
    pub at: Option<SystemTime>,
}

/// A file diff attached to a completed tool call (e.g. ACP `diff` content or Claude's
/// `originalFile` + edit output).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FileDiff {
    pub path: PathBuf,
    /// Full file text before the edit; `None` when the file was created.
    pub old_text: Option<String>,
    /// Full file text after the edit.
    pub new_text: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolEntry {
    /// Local time of ToolStart, independent of the turn clock and view lifetime.
    pub started: Instant,
    pub tool_use_id: String,
    /// Raw tool name reported by the agent (`"Edit"`, `"edit_file"`, `"mcp_flux_get_diagnostics"`).
    pub name: String,
    pub input: Value,
    pub call: ToolCall,
    pub state: ToolState,
    pub result: Option<ToolResult>,
    /// Nested subagent conversation entries (when `Capabilities::live_subagents` is true).
    pub children: Vec<Entry>,
    pub task: Option<TaskProgress>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ToolState {
    Streaming,
    Waiting,
    Running,
    Done,
    Failed,
    Denied,
    Interrupted,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ToolResult {
    pub text: String,
    pub is_error: bool,
    pub images: Vec<ImageAttachment>,
    /// File diffs produced by this tool call (enables rollback and Commit changelist for both
    /// Claude and ACP agents).
    pub diffs: Vec<FileDiff>,
    /// Raw agent-specific structured output, when available — only the fields Flux reads
    /// ([`slim_tool_result`]).
    pub structured: Option<Value>,
}

/// The fields of a tool's own result object that Flux reads (release 0.9.0, step «heap»); the
/// rest — a Read's file text or base64 picture, a Write's whole content, an edit's old and new
/// strings — stays in the transcript on disk. A restored chat used to keep all of it
/// (≈ 0.4 MB per MB of a transcript, mostly pictures read as base64).
///
/// Readers: diff cards, rollback and the Commit changelist (`type`, `structuredPatch`,
/// `originalFile`, `filePath`); shell cards (`stdout`, `stderr`, `interrupted`); Read's lines
/// (`file.startLine`, `numLines`, `totalLines`, `filePath`); subagents (`agentId`, `status`,
/// `content` blocks, `totalToolUseCount`, `totalDurationMs`); plans (`plan`), web search
/// (`results`), web fetch (`result`), questions (`answers`), tasks (`task.id`).
/// Not an object (an error's text): nothing is read, `None`.
pub fn slim_tool_result(result: &Value) -> Option<Value> {
    const KEEP: &[&str] = &[
        "type",
        "structuredPatch",
        "originalFile",
        "filePath",
        "stdout",
        "stderr",
        "interrupted",
        "agentId",
        "status",
        "totalToolUseCount",
        "totalDurationMs",
        "plan",
        "results",
        "result",
        "answers",
        "task",
    ];
    const FILE_KEEP: &[&str] = &["filePath", "startLine", "numLines", "totalLines"];
    let object = result.as_object()?;
    let mut slim = serde_json::Map::new();
    for (key, value) in object {
        if KEEP.contains(&key.as_str()) {
            slim.insert(key.clone(), value.clone());
        } else if key == "content" && value.is_array() {
            // A subagent's text blocks (a Write's `content` is the whole file: dropped).
            slim.insert(key.clone(), value.clone());
        } else if key == "file"
            && let Some(file) = value.as_object()
        {
            let file: serde_json::Map<String, Value> = file
                .iter()
                .filter(|(key, _)| FILE_KEEP.contains(&key.as_str()))
                .map(|(key, value)| (key.clone(), value.clone()))
                .collect();
            slim.insert(key.clone(), Value::Object(file));
        }
    }
    Some(Value::Object(slim))
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TaskProgress {
    pub description: Option<String>,
    pub last_tool: Option<String>,
    pub tokens: Option<u64>,
    pub tool_uses: Option<u64>,
    pub status: Option<String>,
    pub summary: Option<String>,
    pub background: bool,
}

/// Normalized tool invocation categories rendered by the chat and step-group summary.
#[derive(Debug, Clone, PartialEq)]
pub enum ToolCall {
    Read {
        path: PathBuf,
        offset: Option<u64>,
        limit: Option<u64>,
    },
    Edit {
        path: PathBuf,
        old: String,
        new: String,
        replace_all: bool,
    },
    Write {
        path: PathBuf,
        content: String,
    },
    NotebookEdit {
        path: PathBuf,
    },
    Command {
        command: String,
        description: Option<String>,
        background: bool,
    },
    Search {
        pattern: String,
        path: Option<String>,
    },
    Glob {
        pattern: String,
    },
    WebFetch {
        url: String,
    },
    WebSearch {
        query: String,
    },
    Subagent {
        description: String,
        subagent_type: Option<String>,
        prompt: String,
        background: bool,
    },
    TaskCreate {
        subject: String,
    },
    TaskUpdate {
        task_id: String,
        status: Option<String>,
    },
    TodoWrite {
        todos: Vec<TaskItem>,
    },
    AskUserQuestion {
        questions: Vec<Question>,
    },
    ExitPlanMode {
        plan: String,
    },
    EnterPlanMode,
    Skill {
        name: String,
    },
    Mcp {
        server: String,
        tool: String,
    },
    /// Generated bytes travel in ToolResult.images, never in the prompt or path.
    ImageGeneration {
        prompt: String,
        revised_prompt: Option<String>,
        saved_path: Option<PathBuf>,
    },
    /// Any other agent-specific tool with an agent-provided display title.
    Other {
        title: String,
    },
}

impl ToolCall {
    pub fn edited_path(&self) -> Option<&PathBuf> {
        match self {
            ToolCall::Edit { path, .. }
            | ToolCall::Write { path, .. }
            | ToolCall::NotebookEdit { path } => Some(path),
            _ => None,
        }
    }
}

/// One question in an interactive prompt (`AskUserQuestion` or ACP `elicitation/create`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Question {
    pub question: String,
    /// Short chip label (optional; may be empty for ACP forms).
    pub header: String,
    pub options: Vec<QuestionOption>,
    pub multi_select: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QuestionOption {
    /// Option value sent back to the agent (e.g. `"1"` for ACP `oneOf`/`anyOf`, or equal to
    /// `label` for Claude).
    pub value: String,
    pub label: String,
    pub description: String,
    pub preview: Option<String>,
}

/// One item in the agent's task checklist.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TaskItem {
    pub id: String,
    pub subject: String,
    pub active_form: Option<String>,
    pub status: TaskStatus,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TaskStatus {
    Pending,
    InProgress,
    Completed,
}

impl TaskStatus {
    pub fn from_wire(status: &str) -> Self {
        match status {
            "in_progress" => TaskStatus::InProgress,
            "completed" | "done" => TaskStatus::Completed,
            _ => TaskStatus::Pending,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    Interrupted,
    Compacted {
        trigger: String,
        pre_tokens: Option<u64>,
        post_tokens: Option<u64>,
    },
    Retrying {
        attempt: u32,
        max: u32,
        error: Option<String>,
    },
    Error {
        kind: String,
        text: String,
    },
    Denied {
        tool: String,
        message: String,
    },
    Info {
        level: String,
        text: String,
    },
    LocalCommand {
        text: String,
        raw: Value,
    },
    Exited {
        code: Option<i32>,
        stderr: Vec<String>,
    },
    /// Blocked by the country check (`country` is `None` when location could not be determined).
    Blocked {
        country: Option<String>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct TurnSummary {
    pub duration: Duration,
    pub cost_usd: f64,
    pub is_error: bool,
    pub reason: Option<String>,
    pub errors: Vec<String>,
    /// Count of new LSP diagnostic errors introduced during this turn, when checked.
    pub new_lsp_errors: Option<usize>,
}

/// An explicit permission choice offered by an ACP agent (`session/request_permission.options`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionOption {
    pub option_id: String,
    pub name: String,
    pub kind: PermissionOptionKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PermissionOptionKind {
    AllowOnce,
    AllowAlways,
    RejectOnce,
    RejectAlways,
}

/// A blocking request waiting for user action.
#[derive(Debug, Clone, PartialEq)]
pub struct Pending {
    /// Request identifier echoed back in [`crate::AgentConnection::answer`].
    pub id: String,
    pub tool_use_id: String,
    pub tool: String,
    pub display_name: String,
    pub description: Option<String>,
    pub input: Value,
    pub kind: PendingKind,
    /// Claude "always allow" permission suggestions.
    pub suggestions: Vec<Value>,
    /// ACP permission choices (`Allow`, `Allow Always`, `Deny`, …).
    pub permission_options: Vec<PermissionOption>,
    pub blocked_path: Option<String>,
    pub reason: Option<String>,
    pub default_to_no: bool,
    pub suppress_always_allow: bool,
    pub from_agent: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum PendingKind {
    Tool,
    Edit(EditProposal),
    Questions(Vec<Question>),
    Plan { plan: String, path: Option<PathBuf> },
}

/// User's response to a [`Pending`] request.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    Allow {
        remember: Vec<Value>,
    },
    Deny {
        message: String,
        interrupt: bool,
    },
    /// User's accepted version of an edit (only editable when
    /// `Capabilities::edit_diff_before_accept` is true).
    Edit {
        text: String,
        remember: Vec<Value>,
    },
    /// Answers to a `PendingKind::Questions` card: `(question_text, chosen_answer)`.
    Answers(Vec<(String, String)>),
    ApprovePlan {
        accept_edits: bool,
    },
    KeepPlanning(String),
    /// Direct selection of an explicit [`PermissionOption::option_id`] (ACP).
    ChooseOption {
        option_id: String,
    },
}

/// A workspace file modified by the agent in this session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChangedFile {
    pub path: PathBuf,
    /// Text before the agent's first change in this session; `None` if created by the agent.
    pub original: Option<String>,
    pub changed_at: SystemTime,
}

/// What changed in [`Session`] after applying an event.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Change {
    Entries,
    Status,
    PendingAdded(String),
    PendingRemoved(String),
    TurnFinished { is_error: bool },
    Idle,
    Title,
    Info,
    Limits,
    Context,
    Tasks,
    Background,
    Queue,
    FilesChanged(Vec<PathBuf>),
    Exited,
}

impl Session {
    /// Creates a new session starting up immediately.
    pub fn new(agent_id: AgentId, cwd: PathBuf) -> Self {
        Self::with_status(agent_id, cwd, Status::Starting)
    }

    /// Creates a lazy draft session (no backend process or saved conversation until first message).
    pub fn draft(agent_id: AgentId, cwd: PathBuf) -> Self {
        Self::with_status(agent_id, cwd, Status::Draft)
    }

    fn with_status(agent_id: AgentId, cwd: PathBuf, status: Status) -> Self {
        Session {
            info: SessionInfo {
                agent_id,
                cwd,
                mode: "default".to_string(),
                ..SessionInfo::default()
            },
            entries: Vec::new(),
            status,
            pending: Vec::new(),
            tasks: Vec::new(),
            background: Vec::new(),
            limits: None,
            context: None,
            cost_usd: 0.0,
            commands: Vec::new(),
            models: Vec::new(),
            changed_files: Vec::new(),
            next_id: 1,
            active_text: None,
            active_thinking: None,
            thinking_base: 0,
            streaming_tools: Vec::new(),
            task_tools: HashMap::new(),
        }
    }

    pub fn is_working(&self) -> bool {
        self.status.is_working()
    }

    pub fn is_draft(&self) -> bool {
        self.status == Status::Draft
    }

    pub fn changed_file(&self, path: &Path) -> Option<&ChangedFile> {
        self.changed_files.iter().find(|file| file.path == path)
    }

    /// Removes `paths` from `changed_files` (after commit or rollback).
    pub fn forget_changed_files(&mut self, paths: &[PathBuf]) -> Vec<Change> {
        let before = self.changed_files.len();
        self.changed_files
            .retain(|file| !paths.iter().any(|path| path == &file.path));
        if self.changed_files.len() == before {
            return Vec::new();
        }
        vec![Change::FilesChanged(paths.to_vec())]
    }

    pub fn pending(&self, id: &str) -> Option<&Pending> {
        self.pending.iter().find(|pending| pending.id == id)
    }

    /// Returns the background/subagent task ID linked to `tool_use_id`, if any.
    pub fn task_id(&self, tool_use_id: &str) -> Option<&str> {
        self.task_tools
            .iter()
            .find(|(_, tool)| tool.as_str() == tool_use_id)
            .map(|(task, _)| task.as_str())
    }

    /// Finds a tool call by its `tool_use_id` anywhere in the conversation (subagents included).
    pub fn tool(&self, tool_use_id: &str) -> Option<&ToolEntry> {
        fn find<'a>(entries: &'a [Entry], id: &str) -> Option<&'a ToolEntry> {
            entries.iter().find_map(|entry| match &entry.kind {
                EntryKind::Tool(tool) if tool.tool_use_id == id => Some(tool.as_ref()),
                EntryKind::Tool(tool) => find(&tool.children, id),
                _ => None,
            })
        }
        find(&self.entries, tool_use_id)
    }

    /// Finds a mutable tool call by its `tool_use_id` anywhere in the conversation.
    pub fn tool_mut(&mut self, tool_use_id: &str) -> Option<&mut ToolEntry> {
        fn find<'a>(entries: &'a mut [Entry], id: &str) -> Option<&'a mut ToolEntry> {
            for entry in entries {
                if let EntryKind::Tool(tool) = &mut entry.kind {
                    if tool.tool_use_id == id {
                        return Some(tool.as_mut());
                    }
                    if let Some(found) = find(&mut tool.children, id) {
                        return Some(found);
                    }
                }
            }
            None
        }
        find(&mut self.entries, tool_use_id)
    }

    /// Records a user message locally and transitions out of `Draft`/`Idle` into `Working`.
    /// Messages sent while working without `Priority::Now` stay queued at the tail of `entries`
    /// only when tracked by a `uuid` so lifecycle events can settle them.
    pub fn push_user(&mut self, uuid: Option<String>, input: &UserInput) -> Vec<Change> {
        let queued = uuid.is_some() && self.is_working() && input.priority != Some(Priority::Now);
        if !queued {
            self.finish_streams();
        }
        let id = self.alloc_id();
        self.entries.push(Entry {
            id,
            kind: EntryKind::User(UserEntry {
                uuid,
                text: input.text.clone(),
                images: input.images.clone(),
                queued,
                cancelled: false,
                at: Some(SystemTime::now()),
            }),
        });
        if !self.is_working() {
            self.set_working(Activity::Requesting);
        }
        vec![Change::Entries, Change::Status, Change::Queue]
    }

    /// Convenience wrapper over [`Self::push_user`] for text + images.
    pub fn push_user_message(
        &mut self,
        text: String,
        images: Vec<ImageAttachment>,
        uuid: Option<String>,
    ) -> EntryId {
        self.finish_streams();
        let queued = uuid.is_some() && self.status.is_working();
        let id = self.alloc_id();
        self.entries.push(Entry {
            id,
            kind: EntryKind::User(UserEntry {
                uuid,
                text,
                images,
                queued,
                cancelled: false,
                at: Some(SystemTime::now()),
            }),
        });
        if !queued {
            self.set_working(Activity::Requesting);
        }
        id
    }

    /// Appends a host notice above any queued user messages, skipping duplicates right before it.
    pub fn push_notice(&mut self, notice: Notice) -> Vec<Change> {
        let at = self.queued_tail_start();
        let repeated = at
            .checked_sub(1)
            .and_then(|last| self.entries.get(last))
            .is_some_and(|entry| matches!(&entry.kind, EntryKind::Notice(last) if *last == notice));
        if repeated {
            return Vec::new();
        }
        self.push(EntryKind::Notice(notice));
        vec![Change::Entries]
    }

    /// Resolves a pending card locally (used after sending the answer to the backend or resolving
    /// a plugin confirmation card).
    pub fn resolve(&mut self, id: &str, answer: &Answer) -> Vec<Change> {
        let Some(index) = self.pending.iter().position(|pending| pending.id == id) else {
            return Vec::new();
        };
        let pending = self.pending.remove(index);
        let state = match answer {
            Answer::Deny { .. } | Answer::KeepPlanning(_) => ToolState::Denied,
            _ => ToolState::Running,
        };
        if let Some(tool) = self.tool_mut(&pending.tool_use_id) {
            tool.state = state;
        }
        if self.pending.is_empty() && self.status == Status::WaitingForUser {
            self.set_working(Activity::Tool(pending.display_name.clone()));
        }
        vec![
            Change::PendingRemoved(pending.id),
            Change::Entries,
            Change::Status,
        ]
    }

    // --- `!` shell commands ---

    pub fn start_shell(&mut self, command: String) -> (EntryId, Vec<Change>) {
        let id = self.push(EntryKind::Shell(ShellEntry {
            command,
            output: String::new(),
            state: ShellState::Running,
            exit_code: None,
            duration: None,
            started: Some(Instant::now()),
            delivered: false,
        }));
        (id, vec![Change::Entries])
    }

    pub fn shell_output(&mut self, id: EntryId, text: &str) -> Vec<Change> {
        let Some(EntryKind::Shell(shell)) = self.entry_mut(id).map(|entry| &mut entry.kind) else {
            return Vec::new();
        };
        crate::shell::append(&mut shell.output, text);
        if shell.output.len() > SHELL_SHOWN_LIMIT {
            let from = shell.output.len() - SHELL_SHOWN_KEEP;
            let from = shell.output[from..]
                .find('\n')
                .map_or(from, |line| from + line + 1);
            let from = (from..=shell.output.len())
                .find(|at| shell.output.is_char_boundary(*at))
                .unwrap_or(shell.output.len());
            shell.output.replace_range(..from, SHELL_CUT_MARK);
        }
        vec![Change::Entries]
    }

    pub fn shell_ended(
        &mut self,
        id: EntryId,
        state: ShellState,
        exit_code: Option<i32>,
        duration: Option<Duration>,
    ) -> Vec<Change> {
        let Some(EntryKind::Shell(shell)) = self.entry_mut(id).map(|entry| &mut entry.kind) else {
            return Vec::new();
        };
        shell.state = state;
        shell.exit_code = exit_code;
        shell.duration = duration;
        vec![Change::Entries]
    }

    pub fn shell_delivered(&mut self, id: EntryId) -> Vec<Change> {
        let Some(EntryKind::Shell(shell)) = self.entry_mut(id).map(|entry| &mut entry.kind) else {
            return Vec::new();
        };
        shell.delivered = true;
        vec![Change::Entries]
    }

    // --- History restore helpers (used by agent factories loading saved transcripts) ---

    pub fn restore_user(
        &mut self,
        uuid: Option<String>,
        text: String,
        images: Vec<ImageAttachment>,
        at: Option<SystemTime>,
    ) {
        self.push(EntryKind::User(UserEntry {
            uuid,
            text,
            images,
            queued: false,
            cancelled: false,
            at,
        }));
    }

    pub fn restore_entry(&mut self, kind: EntryKind) {
        self.push(kind);
    }

    pub fn restore_changed_at(&mut self, path: &Path, at: SystemTime) {
        if let Some(file) = self.changed_files.iter_mut().find(|file| file.path == path) {
            file.changed_at = at;
        }
    }

    pub fn restore_shell(&mut self, command: String) {
        self.push(EntryKind::Shell(ShellEntry {
            command,
            output: String::new(),
            state: ShellState::Done,
            exit_code: None,
            duration: None,
            started: None,
            delivered: true,
        }));
    }

    pub fn restore_shell_output(&mut self, output: String, exit_code: Option<i32>) -> bool {
        match self.entries.last_mut().map(|entry| &mut entry.kind) {
            Some(EntryKind::Shell(shell))
                if shell.output.is_empty() && shell.exit_code.is_none() =>
            {
                shell.output = output;
                shell.exit_code = exit_code;
                true
            }
            _ => false,
        }
    }

    pub fn last_entry(&self) -> Option<&EntryKind> {
        self.entries.last().map(|entry| &entry.kind)
    }

    pub fn finish_restore(&mut self) {
        self.finish_streams();
        self.mark_running(ToolState::Interrupted);
        self.pending.clear();
        self.background.clear();
        self.status = Status::Idle;
    }

    /// Lets the conversation go from memory (release 0.9.0, «lazy chats»): a chat out of sight
    /// for long reads it from its transcript again when shown ([`Self::prepend_history`]). The
    /// rest stays — info, status, tasks, limits, the changed files of the commit panel — and the
    /// entry ids go on from where they were, so an id held anywhere never names another entry.
    pub fn drop_conversation(&mut self) -> Vec<Change> {
        self.entries = Vec::new();
        self.active_text = None;
        self.active_thinking = None;
        self.thinking_base = 0;
        self.streaming_tools.clear();
        self.task_tools.clear();
        vec![Change::Entries]
    }

    /// Prepends loaded history entries ahead of any entries already recorded in this session.
    pub fn prepend_history(&mut self, mut saved: Session) -> Vec<Change> {
        fn renumber(entries: &mut [Entry], next: &mut EntryId) {
            for entry in entries {
                entry.id = *next;
                *next += 1;
                if let EntryKind::Tool(tool) = &mut entry.kind {
                    renumber(&mut tool.children, next);
                }
            }
        }
        renumber(&mut saved.entries, &mut self.next_id);
        saved.entries.append(&mut self.entries);
        self.entries = saved.entries;
        for file in saved.changed_files {
            if !self
                .changed_files
                .iter()
                .any(|known| known.path == file.path)
            {
                self.changed_files.push(file);
            }
        }
        if self.tasks.is_empty() {
            self.tasks = saved.tasks;
        }
        let info = &mut self.info;
        info.session_id = info.session_id.take().or(saved.info.session_id);
        info.title = info.title.take().or(saved.info.title);
        info.model = info.model.take().or(saved.info.model);
        vec![Change::Entries, Change::Title, Change::Info, Change::Tasks]
    }

    /// Drops entries from `id` onward (used for edit-and-resend).
    pub fn truncate_from(&mut self, id: EntryId) -> Vec<Change> {
        let Some(start) = self.entries.iter().position(|entry| entry.id == id) else {
            return Vec::new();
        };
        self.entries.truncate(start);
        let mut changes: Vec<Change> = self
            .pending
            .drain(..)
            .map(|pending| Change::PendingRemoved(pending.id))
            .collect();
        self.active_text = None;
        self.active_thinking = None;
        self.thinking_base = 0;
        self.streaming_tools.clear();
        self.task_tools.clear();
        self.background.clear();
        self.status = Status::Starting;
        changes.extend([
            Change::Entries,
            Change::Status,
            Change::Background,
            Change::Queue,
        ]);
        changes
    }

    // --- Turn summaries & file rollbacks ---

    /// Files changed during the turn ending at `turn_end`, in the order they were first edited.
    pub fn turn_changes(&self, turn_end: EntryId) -> Vec<TurnFile> {
        let Some(end) = self.entries.iter().position(|entry| entry.id == turn_end) else {
            return Vec::new();
        };
        let start = self.entries[..end]
            .iter()
            .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
            .map_or(0, |index| index + 1);
        let mut files = Vec::new();
        collect_turn_changes(&self.entries[start..end], &mut files);
        files
    }

    /// Files changed after user message `user` (subagents included), with before/after snapshots.
    pub fn restores_after(&self, user: EntryId) -> Vec<FileRestore> {
        let Some(start) = self.entries.iter().position(|entry| entry.id == user) else {
            return Vec::new();
        };
        let mut files = Vec::new();
        collect_restores(&self.entries[start + 1..], &mut files);
        files
    }

    /// Files changed during the turn ending at `turn_end`, with before/after snapshots.
    pub fn turn_restores(&self, turn_end: EntryId) -> Vec<FileRestore> {
        let Some(end) = self.entries.iter().position(|entry| entry.id == turn_end) else {
            return Vec::new();
        };
        let start = self.entries[..end]
            .iter()
            .rposition(|entry| matches!(entry.kind, EntryKind::TurnEnd(_)))
            .map_or(0, |index| index + 1);
        let mut files = Vec::new();
        collect_restores(&self.entries[start..end], &mut files);
        files
    }

    /// Before/after snapshot for a single edit tool entry (subagents included).
    pub fn edit_restore(&self, tool: EntryId) -> Option<FileRestore> {
        match &self.entry(tool)?.kind {
            EntryKind::Tool(tool) => restore_of(tool),
            _ => None,
        }
    }

    // --- Event application ---

    /// Applies one protocol-agnostic [`AgentEvent`] to this session and returns what changed.
    pub fn apply_event(&mut self, event: AgentEvent) -> Vec<Change> {
        let mut changes = Vec::new();
        match event {
            AgentEvent::Ready {
                session_id,
                version,
                account,
                tier,
                models,
                modes,
                efforts,
                current_model,
                current_mode,
                current_effort,
                commands,
            } => {
                if let Some(id) = session_id.filter(|id| !id.is_empty()) {
                    self.info.session_id = Some(id);
                }
                if version.is_some() {
                    self.info.version = version;
                }
                if account.is_some() {
                    self.info.account = account;
                }
                if tier.is_some() {
                    self.info.tier = tier;
                }
                if !models.is_empty() {
                    self.models = models;
                }
                if !modes.is_empty() {
                    self.info.available_modes = modes;
                }
                if !efforts.is_empty() {
                    self.info.available_efforts = efforts;
                }
                if !commands.is_empty() {
                    self.commands = commands;
                }
                if current_model.is_some() {
                    self.info.model = current_model;
                }
                if let Some(mode) = current_mode {
                    self.info.mode = mode;
                }
                if current_effort.is_some() {
                    self.info.effort = current_effort;
                }
                if matches!(self.status, Status::Starting) {
                    self.status = Status::Idle;
                    changes.push(Change::Status);
                }
                changes.push(Change::Info);
            }
            AgentEvent::SessionInit {
                session_id,
                model,
                mode,
                effort,
                version,
                tools,
                terminal_commands,
                mcp_servers,
            } => {
                if let Some(id) = session_id.filter(|id| !id.is_empty()) {
                    self.info.session_id = Some(id);
                }
                if let Some(model) = model.filter(|model| !model.is_empty()) {
                    self.info.model = Some(model);
                }
                if let Some(mode) = mode.filter(|mode| !mode.is_empty()) {
                    self.info.mode = mode;
                }
                // Claude Code's init doesn't say the effort (2.1.292): the one the session started
                // with or was switched to stays, instead of turning into "the model's default" each
                // turn.
                if effort.is_some() {
                    self.info.effort = effort;
                }
                if let Some(version) = version.filter(|v| !v.is_empty()) {
                    self.info.version = Some(version);
                }
                self.info.tools = tools;
                self.info.terminal_commands = terminal_commands;
                self.info.mcp_servers = mcp_servers;
                changes.push(Change::Info);
            }
            AgentEvent::MessageStart => {
                self.finish_streaming_blocks();
            }
            AgentEvent::UserReplay {
                uuid,
                text,
                images,
                at,
            } => {
                self.finish_streams();
                self.push(EntryKind::User(UserEntry {
                    uuid,
                    text,
                    images,
                    queued: false,
                    cancelled: false,
                    at,
                }));
                changes.push(Change::Entries);
            }
            AgentEvent::UserLifecycle { uuid, state } => {
                if let Some(index) = self.entries.iter().rposition(|entry| {
                    matches!(&entry.kind, EntryKind::User(user) if user.uuid.as_deref() == Some(uuid.as_str()))
                }) {
                    let started_queued = matches!(
                        (&self.entries[index].kind, state),
                        (EntryKind::User(user), MessageLifecycle::Started) if user.queued
                    );
                    if let EntryKind::User(user) = &mut self.entries[index].kind {
                        match state {
                            MessageLifecycle::Queued => user.queued = true,
                            MessageLifecycle::Started | MessageLifecycle::Completed => {
                                user.queued = false;
                            }
                            MessageLifecycle::Cancelled => {
                                if user.queued {
                                    user.cancelled = true;
                                }
                                user.queued = false;
                            }
                        }
                    }
                    if started_queued {
                        self.finish_streams();
                        let entry = self.entries.remove(index);
                        let at = self.queued_tail_start();
                        self.entries.insert(at, entry);
                    }
                    changes.push(Change::Entries);
                    changes.push(Change::Queue);
                }
            }
            AgentEvent::TextStart => {
                self.finish_thinking();
                if self.active_text.is_none() {
                    let id = self.push(EntryKind::Text {
                        text: String::new(),
                        streaming: true,
                    });
                    self.active_text = Some(id);
                }
                self.set_activity(Activity::Responding, &mut changes);
                changes.push(Change::Entries);
            }
            AgentEvent::TextDelta(chunk) => {
                self.finish_thinking();
                if let Some(id) = self.active_text
                    && let Some(entry) = self.entry_mut(id)
                    && let EntryKind::Text { text, .. } = &mut entry.kind
                {
                    text.push_str(&chunk);
                } else {
                    let id = self.push(EntryKind::Text {
                        text: chunk,
                        streaming: true,
                    });
                    self.active_text = Some(id);
                }
                self.set_activity(Activity::Responding, &mut changes);
                changes.push(Change::Entries);
            }
            AgentEvent::TextCommit { text, parent } => {
                if parent.is_none()
                    && let Some(id) = self.active_text.take()
                    && let Some(entry) = self.entry_mut(id)
                    && let EntryKind::Text {
                        text: shown,
                        streaming,
                    } = &mut entry.kind
                {
                    *shown = text;
                    *streaming = false;
                } else {
                    self.push_in(
                        parent.as_deref(),
                        EntryKind::Text {
                            text,
                            streaming: false,
                        },
                    );
                }
                changes.push(Change::Entries);
            }
            AgentEvent::DropStreamedText => {
                if let Some(id) = self.active_text.take() {
                    self.entries.retain(|entry| entry.id != id);
                    changes.push(Change::Entries);
                }
            }
            AgentEvent::ThinkingStart => {
                self.finish_text();
                self.begin_thinking(&mut changes);
            }
            AgentEvent::ThinkingDelta {
                text: chunk,
                tokens,
            } => {
                self.finish_text();
                if self.active_thinking.is_none() {
                    self.begin_thinking(&mut changes);
                }
                if let Some(id) = self.active_thinking
                    && let Some(entry) = self.entry_mut(id)
                    && let EntryKind::Thinking {
                        text,
                        tokens: count,
                        ..
                    } = &mut entry.kind
                {
                    text.push_str(&chunk);
                    if let Some(t) = tokens {
                        *count = t;
                    }
                }
                self.set_activity(
                    Activity::Thinking {
                        tokens: tokens.unwrap_or(0),
                    },
                    &mut changes,
                );
                changes.push(Change::Entries);
            }
            AgentEvent::ThinkingTokens(tokens) => {
                if let Some(id) = self.active_thinking
                    && let Some(entry) = self.entry_mut(id)
                    && let EntryKind::Thinking { tokens: shown, .. } = &mut entry.kind
                {
                    *shown = tokens;
                }
                if matches!(self.status, Status::Working { .. }) {
                    self.set_activity(Activity::Thinking { tokens }, &mut changes);
                }
                changes.push(Change::Entries);
            }
            AgentEvent::ThinkingCommit { text, parent } => {
                self.commit_thinking(parent.as_deref(), &text);
                changes.push(Change::Entries);
            }
            AgentEvent::FinishStreaming => {
                self.finish_streams();
                changes.push(Change::Entries);
            }
            AgentEvent::ToolStart {
                tool_use_id,
                parent,
                name,
                input,
                call,
                state,
                activity_label,
            } => {
                if parent.is_none() {
                    self.finish_streams();
                }
                let id = self.push_in(
                    parent.as_deref(),
                    EntryKind::Tool(Box::new(ToolEntry {
                        started: Instant::now(),
                        tool_use_id,
                        name,
                        input,
                        call,
                        state,
                        result: None,
                        children: Vec::new(),
                        task: None,
                    })),
                );
                if state == ToolState::Streaming {
                    self.streaming_tools.push(id);
                }
                if parent.is_none()
                    && let Some(label) = activity_label
                {
                    self.set_activity(Activity::Tool(label), &mut changes);
                }
                changes.push(Change::Entries);
            }
            AgentEvent::ToolUpdate {
                tool_use_id,
                state,
                input,
                call,
                result,
                task,
            } => {
                let mut touched_files: Vec<(PathBuf, Option<String>)> = Vec::new();
                let mut edited_without_original: Option<PathBuf> = None;
                if let Some(tool) = self.tool_mut(&tool_use_id) {
                    if let Some(state) = state {
                        tool.state = state;
                    }
                    if let Some(input) = input {
                        tool.input = input;
                    }
                    if let Some(call) = call {
                        tool.call = call;
                    }
                    if let Some(task) = task {
                        tool.task = Some(task);
                    }
                    if let Some(result) = result {
                        if !result.diffs.is_empty() {
                            for diff in &result.diffs {
                                touched_files.push((diff.path.clone(), diff.old_text.clone()));
                            }
                        } else if tool.state == ToolState::Done
                            && let Some(path) = tool.call.edited_path().cloned()
                        {
                            let original = result.structured.as_ref().and_then(|structured| {
                                match &structured["originalFile"] {
                                    Value::String(text) => Some(Some(text.clone())),
                                    Value::Null if structured["type"] == "create" => Some(None),
                                    _ => None,
                                }
                            });
                            if let Some(orig) = original {
                                touched_files.push((path, orig));
                            } else {
                                edited_without_original = Some(path);
                            }
                        }
                        tool.result = Some(result);
                    }
                    changes.push(Change::Entries);
                }
                if !touched_files.is_empty() || edited_without_original.is_some() {
                    let now = SystemTime::now();
                    let mut paths = Vec::with_capacity(touched_files.len() + 1);
                    for (path, old_text) in touched_files {
                        if let Some(existing) =
                            self.changed_files.iter_mut().find(|f| f.path == path)
                        {
                            existing.changed_at = now;
                        } else {
                            self.changed_files.push(ChangedFile {
                                path: path.clone(),
                                original: old_text,
                                changed_at: now,
                            });
                        }
                        paths.push(path);
                    }
                    if let Some(path) = edited_without_original {
                        if let Some(existing) =
                            self.changed_files.iter_mut().find(|f| f.path == path)
                        {
                            existing.changed_at = now;
                        }
                        paths.push(path);
                    }
                    changes.push(Change::FilesChanged(paths));
                }
            }
            AgentEvent::ToolTaskProgress {
                task_id,
                tool_use_id,
                progress,
            } => {
                if let Some(tool_id) = tool_use_id {
                    self.task_tools.insert(task_id.clone(), tool_id);
                }
                if let Some(tool_id) = self.task_tools.get(&task_id).cloned()
                    && let Some(tool) = self.tool_mut(&tool_id)
                {
                    let task = tool.task.get_or_insert_with(TaskProgress::default);
                    if progress.description.is_some() {
                        task.description = progress.description;
                    }
                    if progress.last_tool.is_some() {
                        task.last_tool = progress.last_tool;
                    }
                    if progress.tokens.is_some() {
                        task.tokens = progress.tokens;
                    }
                    if progress.tool_uses.is_some() {
                        task.tool_uses = progress.tool_uses;
                    }
                    if progress.status.is_some() {
                        task.status = progress.status;
                    }
                    if progress.summary.is_some() {
                        task.summary = progress.summary;
                    }
                    task.background |= progress.background;
                    changes.push(Change::Entries);
                }
            }
            AgentEvent::PendingRequest(pending) => {
                let id = pending.id.clone();
                if let Some(tool) = self.tool_mut(&pending.tool_use_id) {
                    tool.state = ToolState::Waiting;
                    changes.push(Change::Entries);
                }
                self.pending.push(pending);
                self.status = Status::WaitingForUser;
                changes.push(Change::Status);
                changes.push(Change::PendingAdded(id));
            }
            AgentEvent::PendingResolved {
                request_id,
                interrupted,
            } => {
                if let Some(index) = self.pending.iter().position(|p| p.id == request_id) {
                    let pending = self.pending.remove(index);
                    if interrupted && let Some(tool) = self.tool_mut(&pending.tool_use_id) {
                        tool.state = ToolState::Interrupted;
                        changes.push(Change::Entries);
                    }
                    changes.push(Change::PendingRemoved(request_id));
                    if self.pending.is_empty() && self.status == Status::WaitingForUser {
                        self.status = Status::Working {
                            since: Instant::now(),
                            activity: Activity::Requesting,
                        };
                        changes.push(Change::Status);
                    }
                }
            }
            AgentEvent::TasksUpdated(tasks) => {
                self.tasks = tasks;
                changes.push(Change::Tasks);
            }
            AgentEvent::TaskCreated(item) => {
                if !self.tasks.iter().any(|task| task.id == item.id) {
                    self.tasks.push(item);
                }
                changes.push(Change::Tasks);
            }
            AgentEvent::TaskUpdated {
                id,
                status,
                deleted,
                subject,
                active_form,
            } => {
                if deleted {
                    self.tasks.retain(|task| task.id != id);
                } else if let Some(task) = self.tasks.iter_mut().find(|task| task.id == id) {
                    if let Some(status) = status {
                        task.status = status;
                    }
                    if let Some(subject) = subject {
                        task.subject = subject;
                    }
                    if let Some(active) = active_form {
                        task.active_form = Some(active);
                    }
                }
                changes.push(Change::Tasks);
            }
            AgentEvent::BackgroundTasksUpdated(tasks) => {
                self.background = tasks;
                changes.push(Change::Background);
            }
            AgentEvent::Working(activity) => {
                self.set_activity(activity, &mut changes);
            }
            AgentEvent::WaitingForUser => {
                if self.status != Status::WaitingForUser {
                    self.status = Status::WaitingForUser;
                    changes.push(Change::Status);
                }
            }
            AgentEvent::ContextUpdated(usage) => {
                self.context = Some(usage);
                changes.push(Change::Context);
            }
            AgentEvent::LimitsUpdated(limits) => {
                self.limits = Some(limits);
                changes.push(Change::Limits);
            }
            AgentEvent::TitleUpdated(title) => {
                let title = (!title.is_empty()).then_some(title);
                if self.info.title != title {
                    self.info.title = title;
                    changes.push(Change::Title);
                }
            }
            AgentEvent::ConfigUpdated {
                models,
                modes,
                efforts,
                current_model,
                current_mode,
                current_effort,
            } => {
                if let Some(models) = models {
                    self.models = models;
                }
                if let Some(modes) = modes {
                    self.info.available_modes = modes;
                }
                if let Some(efforts) = efforts {
                    self.info.available_efforts = efforts;
                }
                if let Some(model) = current_model {
                    self.info.model = Some(model);
                }
                if let Some(mode) = current_mode {
                    self.info.mode = mode;
                }
                if let Some(effort) = current_effort {
                    self.info.effort = Some(effort);
                }
                changes.push(Change::Info);
            }
            AgentEvent::CommandsUpdated(commands) => {
                self.commands = commands;
                changes.push(Change::Info);
            }
            AgentEvent::Notice(notice) => {
                self.finish_streams();
                self.push(EntryKind::Notice(notice));
                changes.push(Change::Entries);
            }
            AgentEvent::Interrupted => {
                self.finish_streams();
                self.mark_running(ToolState::Interrupted);
                self.push(EntryKind::Notice(Notice::Interrupted));
                changes.push(Change::Entries);
            }
            AgentEvent::TurnFinished(summary) => {
                self.finish_streams();
                self.cost_usd += summary.cost_usd;
                let is_error = summary.is_error;
                self.push(EntryKind::TurnEnd(summary));
                changes.push(Change::Entries);
                changes.push(Change::TurnFinished { is_error });
            }
            AgentEvent::Idle => {
                let mut cleared_queue = false;
                for entry in &mut self.entries {
                    if let EntryKind::User(user) = &mut entry.kind
                        && user.queued
                    {
                        user.queued = false;
                        cleared_queue = true;
                    }
                }
                if cleared_queue {
                    changes.push(Change::Entries);
                    changes.push(Change::Queue);
                }
                if self.status != Status::Idle {
                    self.finish_streams();
                    for removed in self.pending.drain(..) {
                        changes.push(Change::PendingRemoved(removed.id));
                    }
                    self.status = Status::Idle;
                    changes.push(Change::Status);
                    changes.push(Change::Idle);
                }
            }
            AgentEvent::Exited { code, stderr } => {
                self.finish_streams();
                for removed in self.pending.drain(..) {
                    changes.push(Change::PendingRemoved(removed.id));
                }
                self.mark_running(ToolState::Interrupted);
                for entry in &mut self.entries {
                    if let EntryKind::User(user) = &mut entry.kind
                        && user.queued
                    {
                        user.queued = false;
                        user.cancelled = true;
                    }
                }
                self.background.clear();
                self.status = Status::Exited { code };
                if code != Some(0) || self.entries.is_empty() {
                    self.push(EntryKind::Notice(Notice::Exited { code, stderr }));
                }
                changes.extend([
                    Change::Entries,
                    Change::Background,
                    Change::Status,
                    Change::Exited,
                ]);
            }
            // Host-handled side-effect requests do not mutate the session model directly.
            AgentEvent::McpToolCall { .. }
            | AgentEvent::McpCallCancelled { .. }
            | AgentEvent::EditHook { .. } => {}
        }
        changes
    }

    // --- Internal helpers ---

    fn alloc_id(&mut self) -> EntryId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn push(&mut self, kind: EntryKind) -> EntryId {
        self.push_in(None, kind)
    }

    /// Adds an entry above the queued user messages tail, or into the subagent of `parent`.
    fn push_in(&mut self, parent: Option<&str>, kind: EntryKind) -> EntryId {
        let id = self.alloc_id();
        let entry = Entry { id, kind };
        match parent.and_then(|parent| self.tool_mut(parent)) {
            Some(tool) => tool.children.push(entry),
            None => {
                let at = self.queued_tail_start();
                self.entries.insert(at, entry);
            }
        }
        id
    }

    fn queued_tail_start(&self) -> usize {
        let queued = self
            .entries
            .iter()
            .rev()
            .take_while(|entry| {
                matches!(&entry.kind, EntryKind::User(user) if user.queued && !user.cancelled)
            })
            .count();
        self.entries.len() - queued
    }

    fn last_in_mut(&mut self, parent: Option<&str>) -> Option<&mut Entry> {
        if let Some(parent) = parent {
            return self.tool_mut(parent)?.children.last_mut();
        }
        let at = self.queued_tail_start();
        at.checked_sub(1)
            .and_then(|index| self.entries.get_mut(index))
    }

    fn entry(&self, id: EntryId) -> Option<&Entry> {
        fn find(entries: &[Entry], id: EntryId) -> Option<&Entry> {
            entries.iter().find_map(|entry| {
                if entry.id == id {
                    return Some(entry);
                }
                match &entry.kind {
                    EntryKind::Tool(tool) => find(&tool.children, id),
                    _ => None,
                }
            })
        }
        find(&self.entries, id)
    }

    fn entry_mut(&mut self, id: EntryId) -> Option<&mut Entry> {
        fn find(entries: &mut [Entry], id: EntryId) -> Option<&mut Entry> {
            for entry in entries {
                if entry.id == id {
                    return Some(entry);
                }
                if let EntryKind::Tool(tool) = &mut entry.kind
                    && let Some(found) = find(&mut tool.children, id)
                {
                    return Some(found);
                }
            }
            None
        }
        find(&mut self.entries, id)
    }

    fn begin_thinking(&mut self, changes: &mut Vec<Change>) {
        if let Some(Entry {
            id,
            kind:
                EntryKind::Thinking {
                    text,
                    streaming: streaming @ false,
                    ..
                },
        }) = self.last_in_mut(None)
        {
            let id = *id;
            trim_separator(text);
            if !text.is_empty() {
                text.push_str(THINKING_SEPARATOR);
            }
            *streaming = true;
            self.thinking_base = text.len();
            self.active_thinking = Some(id);
        } else {
            let id = self.push(EntryKind::Thinking {
                text: String::new(),
                tokens: 0,
                streaming: true,
                duration: None,
                started: Instant::now(),
            });
            self.thinking_base = 0;
            self.active_thinking = Some(id);
        }
        self.set_activity(Activity::Thinking { tokens: 0 }, changes);
        changes.push(Change::Entries);
    }

    fn commit_thinking(&mut self, parent: Option<&str>, text: &str) {
        if parent.is_none()
            && let Some(id) = self.active_thinking.take()
        {
            let base = std::mem::take(&mut self.thinking_base);
            if let Some(Entry {
                kind:
                    EntryKind::Thinking {
                        text: shown,
                        streaming,
                        duration,
                        started,
                        ..
                    },
                ..
            }) = self.entry_mut(id)
            {
                if !text.is_empty() {
                    shown.truncate(base.min(shown.len()));
                    shown.push_str(text);
                }
                trim_separator(shown);
                *streaming = false;
                *duration = Some(started.elapsed());
                return;
            }
        }
        if let Some(Entry {
            kind:
                EntryKind::Thinking {
                    text: shown,
                    streaming: false,
                    duration,
                    started,
                    ..
                },
            ..
        }) = self.last_in_mut(parent)
        {
            if !text.trim().is_empty() {
                if !shown.trim().is_empty() {
                    shown.push_str(THINKING_SEPARATOR);
                }
                shown.push_str(text);
            }
            if duration.is_some() {
                *duration = Some(started.elapsed());
            }
            return;
        }
        self.push_in(
            parent,
            EntryKind::Thinking {
                text: text.to_string(),
                tokens: 0,
                streaming: false,
                duration: None,
                started: Instant::now(),
            },
        );
    }

    fn finish_text(&mut self) {
        if let Some(id) = self.active_text.take()
            && let Some(entry) = self.entry_mut(id)
            && let EntryKind::Text { streaming, .. } = &mut entry.kind
        {
            *streaming = false;
        }
    }

    fn finish_thinking(&mut self) {
        if let Some(id) = self.active_thinking.take()
            && let Some(entry) = self.entry_mut(id)
            && let EntryKind::Thinking {
                text,
                streaming,
                duration,
                started,
                ..
            } = &mut entry.kind
        {
            if *streaming {
                *duration = Some(started.elapsed());
            }
            trim_separator(text);
            *streaming = false;
        }
        self.thinking_base = 0;
    }

    fn finish_streaming_blocks(&mut self) {
        self.finish_text();
        self.finish_thinking();
    }

    fn finish_streams(&mut self) {
        self.finish_streaming_blocks();
        for id in std::mem::take(&mut self.streaming_tools) {
            if let Some(Entry {
                kind: EntryKind::Tool(tool),
                ..
            }) = self.entry_mut(id)
                && tool.state == ToolState::Streaming
            {
                tool.state = ToolState::Interrupted;
            }
        }
    }

    fn mark_running(&mut self, state: ToolState) {
        fn mark(entries: &mut [Entry], state: ToolState) {
            for entry in entries {
                if let EntryKind::Tool(tool) = &mut entry.kind {
                    let background = tool.task.as_ref().is_some_and(|task| task.background);
                    if !background
                        && matches!(
                            tool.state,
                            ToolState::Streaming | ToolState::Waiting | ToolState::Running
                        )
                    {
                        tool.state = state;
                    }
                    mark(&mut tool.children, state);
                }
            }
        }
        mark(&mut self.entries, state);
    }

    fn set_working(&mut self, activity: Activity) {
        match &mut self.status {
            Status::Working {
                activity: shown, ..
            } => *shown = activity,
            _ => {
                self.status = Status::Working {
                    since: Instant::now(),
                    activity,
                };
            }
        }
    }

    fn set_activity(&mut self, activity: Activity, changes: &mut Vec<Change>) {
        match &mut self.status {
            Status::Working {
                activity: current, ..
            } => {
                if *current != activity {
                    *current = activity;
                    changes.push(Change::Status);
                }
            }
            _ => {
                self.status = Status::Working {
                    since: Instant::now(),
                    activity,
                };
                changes.push(Change::Status);
            }
        }
    }
}

fn trim_separator(text: &mut String) {
    let kept = text.trim_end().len();
    text.truncate(kept);
}

fn collect_turn_changes(entries: &[Entry], files: &mut Vec<TurnFile>) {
    for entry in entries {
        let EntryKind::Tool(tool) = &entry.kind else {
            continue;
        };
        collect_turn_changes(&tool.children, files);
        if tool.state != ToolState::Done && !command_with_changes(tool) {
            continue;
        }
        let result = tool.result.as_ref();
        let structured = result.and_then(|r| r.structured.as_ref());
        let diffs = result.map(|r| r.diffs.as_slice()).unwrap_or(&[]);

        if diffs.len() > 1 {
            for diff in diffs {
                let created = diff.old_text.is_none();
                let (added, removed) = diff_line_counts(diff.old_text.as_deref(), &diff.new_text);
                record_turn_file(files, &diff.path, added, removed, created);
            }
        } else if let Some(path) = tool
            .call
            .edited_path()
            .filter(|path| !path.as_os_str().is_empty())
        {
            let matching_diff = diffs
                .iter()
                .find(|d| d.path == *path)
                .or_else(|| diffs.first());
            let created = (matches!(tool.call, ToolCall::Write { .. })
                && structured.is_some_and(|r| r["type"] == "create"))
                || matching_diff.is_some_and(|d| d.old_text.is_none());
            let (mut added, removed) = if let Some(s) = structured.filter(|s| {
                s["structuredPatch"]
                    .as_array()
                    .is_some_and(|a| !a.is_empty())
            }) {
                patch_line_counts(s)
            } else if let Some(diff) = matching_diff {
                diff_line_counts(diff.old_text.as_deref(), &diff.new_text)
            } else {
                structured.map_or((0, 0), patch_line_counts)
            };
            if let (true, 0, ToolCall::Write { content, .. }) = (created, added, &tool.call) {
                added = content.lines().count();
            }
            record_turn_file(files, path, added, removed, created);
        } else if !diffs.is_empty() {
            for diff in diffs {
                let created = diff.old_text.is_none();
                let (added, removed) = diff_line_counts(diff.old_text.as_deref(), &diff.new_text);
                record_turn_file(files, &diff.path, added, removed, created);
            }
        }
    }
}

fn record_turn_file(
    files: &mut Vec<TurnFile>,
    path: &Path,
    added: usize,
    removed: usize,
    created: bool,
) {
    match files.iter_mut().find(|file| file.path == path) {
        Some(file) => {
            file.added += added;
            file.removed += removed;
        }
        None => files.push(TurnFile {
            path: path.to_path_buf(),
            added,
            removed,
            created,
        }),
    }
}

fn collect_restores(entries: &[Entry], files: &mut Vec<FileRestore>) {
    for entry in entries {
        let EntryKind::Tool(tool) = &entry.kind else {
            continue;
        };
        collect_restores(&tool.children, files);
        for restore in restores_of(tool) {
            match files.iter_mut().find(|file| file.path == restore.path) {
                Some(file) => file.after = restore.after,
                None => files.push(restore),
            }
        }
    }
}

/// A command that changed files (a Codex command approved outside the sandbox reports them as
/// diffs): they count whether or not it succeeded — a failing script may have written them.
fn command_with_changes(tool: &ToolEntry) -> bool {
    matches!(tool.call, ToolCall::Command { .. })
        && tool
            .result
            .as_ref()
            .is_some_and(|result| !result.diffs.is_empty())
}

fn restores_of(tool: &ToolEntry) -> Vec<FileRestore> {
    if tool.state != ToolState::Done && !command_with_changes(tool) {
        return Vec::new();
    }
    let Some(result) = tool.result.as_ref() else {
        return Vec::new();
    };
    if !result.diffs.is_empty() {
        return result
            .diffs
            .iter()
            .map(|diff| FileRestore {
                path: diff.path.clone(),
                before: diff.old_text.clone(),
                after: Some(diff.new_text.clone()),
            })
            .collect();
    }
    restore_of(tool).into_iter().collect()
}

fn restore_of(tool: &ToolEntry) -> Option<FileRestore> {
    if tool.state != ToolState::Done {
        return None;
    }
    let result = tool.result.as_ref()?;
    if let Some(diff) = result.diffs.first() {
        return Some(FileRestore {
            path: diff.path.clone(),
            before: diff.old_text.clone(),
            after: Some(diff.new_text.clone()),
        });
    }
    let path = tool
        .call
        .edited_path()
        .filter(|path| !path.as_os_str().is_empty())?;
    let structured = result.structured.as_ref()?;
    let created = matches!(tool.call, ToolCall::Write { .. }) && structured["type"] == "create";
    let before = if created {
        None
    } else {
        Some(structured["originalFile"].as_str()?.to_string())
    };
    let after = crate::edits::proposed_text(&tool.name, &tool.input, before.as_deref()).ok();
    Some(FileRestore {
        path: path.clone(),
        before,
        after,
    })
}

fn patch_line_counts(structured: &Value) -> (usize, usize) {
    let mut counts = (0, 0);
    for line in structured["structuredPatch"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|hunk| hunk["lines"].as_array().into_iter().flatten())
        .filter_map(Value::as_str)
    {
        if line.starts_with('+') {
            counts.0 += 1;
        } else if line.starts_with('-') {
            counts.1 += 1;
        }
    }
    counts
}

fn diff_line_counts(old: Option<&str>, new: &str) -> (usize, usize) {
    let Some(old) = old else {
        return (new.lines().count(), 0);
    };
    let old_lines: Vec<&str> = old.lines().collect();
    let new_lines: Vec<&str> = new.lines().collect();
    // Trim common prefix and suffix for an accurate, O(n) estimate of changed lines.
    let prefix = old_lines
        .iter()
        .zip(&new_lines)
        .take_while(|(a, b)| a == b)
        .count();
    let old_rem = &old_lines[prefix..];
    let new_rem = &new_lines[prefix..];
    let suffix = old_rem
        .iter()
        .rev()
        .zip(new_rem.iter().rev())
        .take_while(|(a, b)| a == b)
        .count();
    let removed = old_rem.len() - suffix;
    let added = new_rem.len() - suffix;
    (added, removed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn multi_diff_tool_records_all_turn_files_and_restores() {
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/tmp/project"));
        session.push_user_message("Refactor".into(), vec![], None);
        session.apply_event(AgentEvent::ToolStart {
            tool_use_id: "fc-1".into(),
            parent: None,
            name: "Edit".into(),
            input: json!({}),
            call: ToolCall::Edit {
                path: PathBuf::from("/tmp/project/new.txt"),
                old: String::new(),
                new: String::new(),
                replace_all: false,
            },
            state: ToolState::Running,
            activity_label: None,
        });
        session.apply_event(AgentEvent::ToolUpdate {
            tool_use_id: "fc-1".into(),
            state: Some(ToolState::Done),
            input: None,
            call: None,
            result: Some(ToolResult {
                text: String::new(),
                is_error: false,
                images: Vec::new(),
                diffs: vec![
                    FileDiff {
                        path: PathBuf::from("/tmp/project/old.txt"),
                        old_text: Some("move me\n".into()),
                        new_text: String::new(),
                    },
                    FileDiff {
                        path: PathBuf::from("/tmp/project/new.txt"),
                        old_text: None,
                        new_text: "moved\n".into(),
                    },
                ],
                structured: None,
            }),
            task: None,
        });
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_millis(10),
            cost_usd: 0.0,
            is_error: false,
            reason: None,
            errors: Vec::new(),
            new_lsp_errors: None,
        }));
        let turn_end = session.entries.last().unwrap().id;
        let changes = session.turn_changes(turn_end);
        assert_eq!(changes.len(), 2);
        let restores = session.turn_restores(turn_end);
        assert_eq!(restores.len(), 2);
        assert_eq!(restores[0].path, PathBuf::from("/tmp/project/old.txt"));
        assert_eq!(restores[0].before.as_deref(), Some("move me\n"));
        assert_eq!(restores[1].path, PathBuf::from("/tmp/project/new.txt"));
        assert_eq!(restores[1].before, None);
    }

    #[test]
    fn a_failing_command_s_file_changes_still_belong_to_the_turn() {
        let mut session = Session::new(AgentId::from("chatgpt"), PathBuf::from("/tmp/project"));
        session.push_user_message("Append a line".into(), vec![], None);
        session.apply_event(AgentEvent::ToolStart {
            tool_use_id: "cmd-1".into(),
            parent: None,
            name: "Bash".into(),
            input: json!({}),
            call: ToolCall::Command {
                command: "printf 'value = 20\\n' >> counter.txt; false".into(),
                description: None,
                background: false,
            },
            state: ToolState::Running,
            activity_label: None,
        });
        session.apply_event(AgentEvent::ToolUpdate {
            tool_use_id: "cmd-1".into(),
            state: Some(ToolState::Failed),
            input: None,
            call: None,
            result: Some(ToolResult {
                text: String::new(),
                is_error: true,
                images: Vec::new(),
                diffs: vec![FileDiff {
                    path: PathBuf::from("/tmp/project/counter.txt"),
                    old_text: Some("value = 10\n".into()),
                    new_text: "value = 10\nvalue = 20\n".into(),
                }],
                structured: None,
            }),
            task: None,
        });
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_millis(10),
            cost_usd: 0.0,
            is_error: false,
            reason: None,
            errors: Vec::new(),
            new_lsp_errors: None,
        }));
        let turn_end = session.entries.last().unwrap().id;
        let changes = session.turn_changes(turn_end);
        assert_eq!(changes.len(), 1);
        assert_eq!((changes[0].added, changes[0].removed), (1, 0));
        let restores = session.turn_restores(turn_end);
        assert_eq!(restores.len(), 1);
        assert_eq!(restores[0].before.as_deref(), Some("value = 10\n"));
    }

    #[test]
    fn an_init_without_an_effort_keeps_the_sessions_effort() {
        let init = |effort: Option<&str>| AgentEvent::SessionInit {
            session_id: Some("s1".into()),
            model: Some("claude-opus-5-5".into()),
            mode: None,
            effort: effort.map(str::to_string),
            version: None,
            tools: Vec::new(),
            terminal_commands: Vec::new(),
            mcp_servers: Vec::new(),
        };
        let mut session = Session::new(AgentId::from("claude"), PathBuf::from("/tmp/project"));
        session.info.effort = Some("max".into());
        session.apply_event(init(None));
        assert_eq!(session.info.effort.as_deref(), Some("max"));
        session.apply_event(init(Some("low")));
        assert_eq!(session.info.effort.as_deref(), Some("low"));
    }

    #[test]
    fn session_applies_streaming_tool_diff_and_turn_end() {
        let mut session = Session::draft(AgentId::from("gemini"), PathBuf::from("/tmp/project"));
        assert!(session.is_draft());

        session.push_user_message("Edit hello.txt".into(), vec![], None);
        assert!(session.is_working());

        session.apply_event(AgentEvent::ThinkingDelta {
            text: "Planning edit".into(),
            tokens: Some(42),
        });
        session.apply_event(AgentEvent::ToolStart {
            tool_use_id: "c1".into(),
            parent: None,
            name: "edit_file".into(),
            input: json!({"Path": "/tmp/project/hello.txt"}),
            call: ToolCall::Edit {
                path: PathBuf::from("/tmp/project/hello.txt"),
                old: "a".into(),
                new: "b".into(),
                replace_all: false,
            },
            state: ToolState::Running,
            activity_label: Some("Editing hello.txt".into()),
        });
        let changes = session.apply_event(AgentEvent::ToolUpdate {
            tool_use_id: "c1".into(),
            state: Some(ToolState::Done),
            input: None,
            call: None,
            result: Some(ToolResult {
                text: String::new(),
                is_error: false,
                images: vec![],
                diffs: vec![FileDiff {
                    path: PathBuf::from("/tmp/project/hello.txt"),
                    old_text: Some("a\n".into()),
                    new_text: "b\n".into(),
                }],
                structured: None,
            }),
            task: None,
        });
        assert!(changes.contains(&Change::FilesChanged(vec![PathBuf::from(
            "/tmp/project/hello.txt"
        )])));
        assert_eq!(
            session
                .changed_file(Path::new("/tmp/project/hello.txt"))
                .and_then(|f| f.original.as_deref()),
            Some("a\n")
        );

        session.apply_event(AgentEvent::TextDelta("Done!".into()));
        session.apply_event(AgentEvent::TurnFinished(TurnSummary {
            duration: Duration::from_secs(2),
            cost_usd: 0.0,
            is_error: false,
            reason: Some("end_turn".into()),
            errors: vec![],
            new_lsp_errors: Some(0),
        }));
        session.apply_event(AgentEvent::Idle);

        assert_eq!(session.status, Status::Idle);
        assert_eq!(session.entries.len(), 5); // User, Thinking, Tool, Text, TurnEnd

        let turn_end_id = session.entries.last().unwrap().id;
        let files = session.turn_changes(turn_end_id);
        assert_eq!(files.len(), 1);
        assert_eq!(files[0].added, 1);
        assert_eq!(files[0].removed, 1);
        assert!(!files[0].created);

        let restores = session.turn_restores(turn_end_id);
        assert_eq!(restores.len(), 1);
        assert_eq!(restores[0].before.as_deref(), Some("a\n"));
        assert_eq!(restores[0].after.as_deref(), Some("b\n"));
    }

    #[test]
    fn queued_message_clears_on_lifecycle_and_idle_and_separates_streams() {
        let mut session = Session::draft(AgentId::from("gemini"), PathBuf::from("/tmp/project"));
        session.push_user(
            Some("acp-msg-1".into()),
            &UserInput {
                text: "First".into(),
                ..UserInput::default()
            },
        );
        session.apply_event(AgentEvent::TextDelta("Working on first...".into()));

        // A follow-up sent while working with a UUID starts queued.
        session.push_user(
            Some("acp-msg-2".into()),
            &UserInput {
                text: "Second".into(),
                ..UserInput::default()
            },
        );
        assert!(matches!(
            &session.entries.last().unwrap().kind,
            EntryKind::User(user) if user.queued && user.text == "Second"
        ));

        // When the backend starts the follow-up, streaming finishes and the entry unqueues in place.
        session.apply_event(AgentEvent::UserLifecycle {
            uuid: "acp-msg-2".into(),
            state: MessageLifecycle::Started,
        });
        session.apply_event(AgentEvent::TextDelta("Answer to second".into()));
        session.apply_event(AgentEvent::Idle);

        assert_eq!(session.entries.len(), 4);
        assert!(matches!(
            &session.entries[1].kind,
            EntryKind::Text { text, streaming: false } if text == "Working on first..."
        ));
        assert!(matches!(
            &session.entries[2].kind,
            EntryKind::User(user) if !user.queued && user.text == "Second"
        ));
        assert!(matches!(
            &session.entries[3].kind,
            EntryKind::Text { text, streaming: false } if text == "Answer to second"
        ));

        // Untracked messages (uuid: None) never stick as queued, and Idle clears any lingering queued flag.
        session.push_user(
            Some("acp-msg-3".into()),
            &UserInput {
                text: "Third".into(),
                ..UserInput::default()
            },
        );
        session.push_user(
            None,
            &UserInput {
                text: "Untracked".into(),
                ..UserInput::default()
            },
        );
        assert!(matches!(
            &session.entries.last().unwrap().kind,
            EntryKind::User(user) if !user.queued && user.text == "Untracked"
        ));
        session.push_user(
            Some("acp-msg-4".into()),
            &UserInput {
                text: "Fourth".into(),
                ..UserInput::default()
            },
        );
        assert!(matches!(
            &session.entries.last().unwrap().kind,
            EntryKind::User(user) if user.queued && user.text == "Fourth"
        ));
        session.apply_event(AgentEvent::Idle);
        assert!(
            session
                .entries
                .iter()
                .all(|e| !matches!(&e.kind, EntryKind::User(user) if user.queued))
        );
    }
}
