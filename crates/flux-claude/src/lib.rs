//! Claude Code agent factory without UI (ADR-030, multi-agent factory): Flux drives the user's
//! own `claude` CLI in host mode — JSON lines in both directions, the same protocol the Agent SDK
//! uses — and adapts it to [`flux_agent::AgentFactory`] and [`flux_agent::AgentConnection`].
//!
//! - [`factory`]: [`ClaudeFactory`] and [`ClaudeConnection`] implementing the `flux-agent` traits.
//! - [`cli`]: where `claude` is, its version, whether the user is signed in, the launch arguments.
//! - [`protocol`]: the frames on the wire (tolerant parsing) and the frames Flux writes.
//! - [`process`]: one `claude` process — reader and writer threads, control requests and answers.
//! - [`translate`]: pure translation from Claude frames into [`flux_agent::AgentEvent`]s.
//! - [`transcript`]: past sessions of a project from `~/.claude/projects`.
//! - [`shell`]: Claude's `<bash-input>` / `<bash-stdout>` records over [`flux_agent::shell`].
//! - [`region`]: Claude's `~/.claude/settings.json` proxy lookup over [`flux_agent::region`].
//! - [`edits`], [`mcp`], [`session`]: re-exports of the shared [`flux_agent`] modules.

pub mod cli;
pub mod edits;
pub mod factory;
pub mod mcp;
pub mod process;
pub mod protocol;
pub mod region;
pub mod session;
pub mod shell;
pub mod transcript;
pub mod translate;
mod types;

pub use cli::{AuthStatus, Cli, LaunchOptions};
pub use factory::{AGENT_ID, ClaudeConnection, ClaudeFactory};
pub use mcp::{McpReply, McpServer, ToolOutput, ToolSpec};
pub use process::{Process, ProcessEvent};
pub use protocol::{CliRequest, HostRequest, Incoming};
pub use session::{
    Activity, Answer, Change, ChangedFile, Entry, EntryId, EntryKind, FileRestore, Notice, Pending,
    PendingKind, SavedSession, Session, SessionInfo, ShellEntry, ShellState, Status, TaskItem,
    TaskStatus, ToolCall, ToolEntry, ToolResult, ToolState, TurnFile,
};
pub use translate::ClaudeTranslator;
pub use types::{
    BackgroundTask, ContextUsage, Effort, EffortOption, ImageAttachment, LimitStatus, LimitWindow,
    ModeOption, ModeRole, ModelOption, PermissionMode, Priority, RateLimits, SlashCommand,
    UserInput, claude_efforts, claude_modes,
};
