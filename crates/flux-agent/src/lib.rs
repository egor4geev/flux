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

/// Contracts: the types and traits agents, the window and plugins hand each other.
mod api;
/// The conversation model, edit proposals and the MCP tool model, without I/O.
mod model {
    pub mod edits;
    pub mod factory;
    pub mod mcp;
    pub mod session;
    pub mod types;
}
/// The outside world: the MCP bridge, the picture cache on disk, the IP country check, `!` commands.
mod services {
    pub mod mcp_bridge;
    pub mod picture_store;
    pub mod project_files;
    pub mod region;
    pub mod shell;
}
pub mod config {
    //! Per-agent settings schema and persisted configuration.
    //!
    //! Each [`crate::AgentFactory`] declares its own agent-specific settings via [`SettingField`].
    //! Settings -> Agents -> `<Agent>` renders those fields without hardcoding agent-specific UI.

    pub use crate::api::{AgentSettings, ProxyConfig, SelectOption, SettingField, SettingKind};
}

pub use api::{
    AgentConnection, AgentDescriptor, AgentError, AgentEvent, AgentFactory, AgentIcon,
    AgentSettings, AgentStatus, AuthMethod, BackgroundTask, Capabilities, ContextUsage,
    EffortOption, FileDiff, FileRestore, ImageAttachment, InstallOption, LimitGroup, LimitStatus,
    LimitWindow, McpReply, MessageLifecycle, ModeOption, ModeRole, ModelOption, Notice,
    PendingKind, PermissionOption, PermissionOptionKind, Priority, ProxyConfig, Question,
    QuestionOption, RateLimits, SavedSession, SelectOption, SessionCatalog, SessionStartOptions,
    SettingField, SettingKind, ShellEvent, SlashCommand, TaskItem, TaskProgress, TaskStatus,
    TerminalCommand, ToolCall, ToolResult, ToolSpec, ToolState, TurnFile, TurnSummary, UserInput,
};
pub use model::edits::EditProposal;
pub use model::factory::AgentRegistry;
pub use model::mcp::{McpServer, ToolOutput};
pub use model::session::{
    Activity, Answer, Change, ChangedFile, Entry, EntryId, EntryKind, Pending, Session,
    SessionInfo, ShellEntry, ShellState, Status, ToolEntry, UserEntry,
};
pub use model::types::{AgentId, find_mode_by_role};
pub use model::{edits, factory, mcp, session, types};
pub use services::picture_store::ImageBytes;
pub use services::project_files::project_file;
pub use services::region::{Location, RouteKey};
pub use services::shell::ShellCommand;
pub use services::{mcp_bridge, picture_store, region, shell};
