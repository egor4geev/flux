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
    AgentId, BackgroundTask, ContextUsage, EffortOption, ImageAttachment, ModeOption, ModelOption,
    RateLimits, SlashCommand,
};

/// Stable identifier of an entry while the session lives (tracks per-entry UI state such as
/// expanded/collapsed or copied).
pub type EntryId = u64;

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
    /// Tool call ID -> entry ID (for fast updates).
    tool_entries: HashMap<String, EntryId>,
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
    /// Raw agent-specific structured output, when available.
    pub structured: Option<Value>,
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
            tool_entries: HashMap::new(),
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

    /// Records a user message locally and transitions out of `Draft`/`Idle` into `Working`.
    pub fn push_user_message(
        &mut self,
        text: String,
        images: Vec<ImageAttachment>,
        uuid: Option<String>,
    ) -> EntryId {
        self.finish_streams();
        let queued = self.status.is_working();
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
            self.status = Status::Working {
                since: Instant::now(),
                activity: Activity::Requesting,
            };
        }
        id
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
        self.rebuild_tool_index();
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
            } => {
                if let Some(id) = session_id {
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
            AgentEvent::UserReplay { text, images } => {
                self.finish_streams();
                let id = self.alloc_id();
                self.entries.push(Entry {
                    id,
                    kind: EntryKind::User(UserEntry {
                        uuid: None,
                        text,
                        images,
                        queued: false,
                        cancelled: false,
                        at: None,
                    }),
                });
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
                    let id = self.alloc_id();
                    self.entries.push(Entry {
                        id,
                        kind: EntryKind::Text {
                            text: chunk,
                            streaming: true,
                        },
                    });
                    self.active_text = Some(id);
                }
                self.set_activity(Activity::Responding, &mut changes);
                changes.push(Change::Entries);
            }
            AgentEvent::ThinkingDelta {
                text: chunk,
                tokens,
            } => {
                self.finish_text();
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
                } else {
                    let id = self.alloc_id();
                    self.entries.push(Entry {
                        id,
                        kind: EntryKind::Thinking {
                            text: chunk,
                            tokens: tokens.unwrap_or(0),
                            streaming: true,
                            duration: None,
                            started: Instant::now(),
                        },
                    });
                    self.active_thinking = Some(id);
                }
                self.set_activity(
                    Activity::Thinking {
                        tokens: tokens.unwrap_or(0),
                    },
                    &mut changes,
                );
                changes.push(Change::Entries);
            }
            AgentEvent::ToolStart {
                tool_use_id,
                name,
                input,
                call,
                state,
                activity_label,
            } => {
                self.finish_streams();
                let id = self.alloc_id();
                self.tool_entries.insert(tool_use_id.clone(), id);
                self.entries.push(Entry {
                    id,
                    kind: EntryKind::Tool(Box::new(ToolEntry {
                        tool_use_id,
                        name,
                        input,
                        call,
                        state,
                        result: None,
                        children: Vec::new(),
                        task: None,
                    })),
                });
                if let Some(label) = activity_label {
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
                let mut touched_files = Vec::new();
                if let Some(&id) = self.tool_entries.get(&tool_use_id)
                    && let Some(entry) = self.entry_mut(id)
                    && let EntryKind::Tool(tool) = &mut entry.kind
                {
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
                        for diff in &result.diffs {
                            touched_files.push((diff.path.clone(), diff.old_text.clone()));
                        }
                        tool.result = Some(result);
                    }
                    changes.push(Change::Entries);
                }
                if !touched_files.is_empty() {
                    let now = SystemTime::now();
                    let mut paths = Vec::with_capacity(touched_files.len());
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
                    changes.push(Change::FilesChanged(paths));
                }
            }
            AgentEvent::PendingRequest(pending) => {
                let id = pending.id.clone();
                if let Some(&entry_id) = self.tool_entries.get(&pending.tool_use_id)
                    && let Some(entry) = self.entry_mut(entry_id)
                    && let EntryKind::Tool(tool) = &mut entry.kind
                {
                    tool.state = ToolState::Waiting;
                    changes.push(Change::Entries);
                }
                self.pending.push(pending);
                self.status = Status::WaitingForUser;
                changes.push(Change::Status);
                changes.push(Change::PendingAdded(id));
            }
            AgentEvent::PendingResolved { request_id } => {
                let before = self.pending.len();
                self.pending.retain(|p| p.id != request_id);
                if self.pending.len() != before {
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
            AgentEvent::BackgroundTasksUpdated(tasks) => {
                self.background = tasks;
                changes.push(Change::Background);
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
                if self.info.title.as_deref() != Some(title.as_str()) {
                    self.info.title = Some(title);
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
                let id = self.alloc_id();
                self.entries.push(Entry {
                    id,
                    kind: EntryKind::Notice(notice),
                });
                changes.push(Change::Entries);
            }
            AgentEvent::TurnFinished(summary) => {
                self.finish_streams();
                self.cost_usd += summary.cost_usd;
                let is_error = summary.is_error;
                let id = self.alloc_id();
                self.entries.push(Entry {
                    id,
                    kind: EntryKind::TurnEnd(summary),
                });
                changes.push(Change::Entries);
                changes.push(Change::TurnFinished { is_error });
            }
            AgentEvent::Idle => {
                self.finish_streams();
                for removed in self.pending.drain(..) {
                    changes.push(Change::PendingRemoved(removed.id));
                }
                self.status = Status::Idle;
                changes.push(Change::Status);
                changes.push(Change::Idle);
            }
            AgentEvent::Exited { code, stderr } => {
                self.finish_streams();
                for removed in self.pending.drain(..) {
                    changes.push(Change::PendingRemoved(removed.id));
                }
                self.status = Status::Exited { code };
                if code.unwrap_or(0) != 0 || !stderr.is_empty() {
                    let id = self.alloc_id();
                    self.entries.push(Entry {
                        id,
                        kind: EntryKind::Notice(Notice::Exited { code, stderr }),
                    });
                    changes.push(Change::Entries);
                }
                changes.push(Change::Status);
                changes.push(Change::Exited);
            }
            // Host-handled side-effect requests do not mutate the session model directly.
            AgentEvent::McpToolCall { .. } | AgentEvent::EditHook { .. } => {}
        }
        changes
    }

    fn alloc_id(&mut self) -> EntryId {
        let id = self.next_id;
        self.next_id += 1;
        id
    }

    fn entry_mut(&mut self, id: EntryId) -> Option<&mut Entry> {
        self.entries.iter_mut().find(|entry| entry.id == id)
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
                streaming,
                duration,
                started,
                ..
            } = &mut entry.kind
        {
            *streaming = false;
            if duration.is_none() {
                *duration = Some(started.elapsed());
            }
        }
    }

    fn finish_streams(&mut self) {
        self.finish_text();
        self.finish_thinking();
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

    fn rebuild_tool_index(&mut self) {
        self.tool_entries.clear();
        for entry in &self.entries {
            if let EntryKind::Tool(tool) = &entry.kind {
                self.tool_entries.insert(tool.tool_use_id.clone(), entry.id);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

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
    }
}
