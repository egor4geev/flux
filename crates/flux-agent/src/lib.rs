//! Common multi-agent contract for Flux (no UI).
//!
//! Every coding agent integrated into Flux (Claude Code, Google Gemini via `agy acp`, and future
//! agents) implements [`AgentFactory`] and [`AgentConnection`] and registers itself in
//! [`AgentRegistry`]. The window, console, settings, commit panel, and remote plugin hub speak
//! only the types in this crate and adapt automatically via [`Capabilities`] and
//! [`AgentDescriptor`].
//!
//! - [`types`]: identifiers, agent metadata, capabilities, models, modes with [`ModeRole`],
//!   thinking levels, rate limits, context usage, user input.
//! - [`config`]: per-agent settings schema (rendered by Settings -> Agents -> `<Agent>`), proxy
//!   routing, and persisted agent settings.
//! - [`session`]: the pure, I/O-free conversation model ([`Session`]) driven by [`AgentEvent`].
//! - [`factory`]: [`AgentFactory`], [`AgentConnection`], [`AgentRegistry`], and [`AgentEvent`].
//! - [`mcp`]: Flux's shared MCP tool model (in-process for Claude, stdio bridge for external agents).
//! - [`mcp_bridge`]: local IPC server and the stdio relay used by `flux --mcp-bridge`.
//! - [`edits`]: file edit proposals, diff helpers, and revert calculations.
//! - [`region`]: public IP country detection keyed by network route ([`RouteKey`]).
//! - [`shell`]: `!` shell command runner shared across agents.

pub mod config;
pub mod edits;
pub mod factory;
pub mod mcp;
pub mod mcp_bridge;
pub mod picture_store;
pub mod region;
pub mod session;
pub mod shell;
pub mod types;

pub use config::{AgentSettings, ProxyConfig, SelectOption, SettingField, SettingKind};
pub use edits::EditProposal;
pub use factory::{
    AgentConnection, AgentError, AgentEvent, AgentFactory, AgentRegistry, AgentStatus, AuthMethod,
    SessionStartOptions, TerminalCommand,
};
pub use mcp::{McpReply, McpServer, ToolOutput, ToolSpec};
pub use picture_store::ImageBytes;
pub use region::{Location, RouteKey};
pub use session::{
    Activity, Answer, Change, ChangedFile, Entry, EntryId, EntryKind, FileDiff, FileRestore,
    Notice, Pending, PendingKind, PermissionOption, PermissionOptionKind, Question, QuestionOption,
    SavedSession, Session, SessionInfo, ShellEntry, ShellState, Status, TaskItem, TaskProgress,
    TaskStatus, ToolCall, ToolEntry, ToolResult, ToolState, TurnFile, TurnSummary, UserEntry,
};
pub use shell::{ShellCommand, ShellEvent};
pub use types::{
    AgentDescriptor, AgentIcon, AgentId, BackgroundTask, Capabilities, ContextUsage, EffortOption,
    ImageAttachment, InstallOption, LimitGroup, LimitStatus, LimitWindow, MessageLifecycle,
    ModeOption, ModeRole, ModelOption, Priority, RateLimits, SessionCatalog, SlashCommand,
    UserInput, find_mode_by_role,
};
