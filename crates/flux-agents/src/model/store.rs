//! Claude Code in the window (stage 9, wiki ADR-030): the hub of the window's Claude sessions.
//! It finds `claude` and checks the sign-in, starts and closes sessions, reports the subscription's
//! limits (one value for all windows, [`LatestLimits`]), and tells the window what needs it: a
//! question for the user, an edit to show in a diff tab, files Claude changed, a session that
//! finished or failed.
//!
//! A session's chat lives in an editor tab ([`crate::chat`]); the console in the left island
//! ([`crate::console`]) lists the sessions (part «Пульт Claude»). Closing a chat's tab doesn't
//! end its session: one that works or waits for the user goes on, an idle one is unloaded — its
//! process stops, the console keeps it, opening it resumes it. Keys, as the Claude Code plugin for
//! JetBrains IDEs: ⌘Esc focuses the console or goes back to the last chat, ⌥⌘K puts the selection
//! into the message.

/// Enums, one per file.
mod enums {
    pub(super) mod activity;
    pub(super) mod cli_state;
    pub(super) mod console_item;
    pub(super) mod refresh_decision;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_runtime_state;
    pub(super) mod agent_store;
    pub(super) mod cached_agent;
    pub(super) mod cached_limits;
    pub(super) mod commit_agents;
    pub(super) mod folder_state;
    pub(super) mod latest_limits;
    pub(super) mod probe_cache;
    pub(super) mod ready_agents;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_runtime_state;
    pub(super) mod agent_status;
    mod agent_store;
    pub(super) mod cache;
    mod cached_agent;
    mod cli_state;
    pub(super) mod commands;
    mod commit_agents;
    pub(super) mod connections;
    mod console_persistence;
    pub(super) mod effort;
    mod folders;
    mod latest_limits;
    pub(super) mod limit_labels;
    mod limits_refresh;
    mod live_runs;
    mod mailbox;
    mod ready_agents;
    pub(super) mod registration;
    pub(super) mod usage_limits;
}

pub use crate::actions::{NewSessionWithAgent, ShowExitDetails, ShowSession, TypeInTerminal};
pub use crate::api::{AgentStoreEvent, LimitLevel};
pub use enums::activity::Activity;
pub use enums::cli_state::CliState;
pub use enums::console_item::ConsoleItem;
use enums::refresh_decision::RefreshDecision;
pub use flux_base::actions::OpenSettings;
pub use implementations::agent_status::attention_title_for;
pub use implementations::agent_status::git_bash_note;
use implementations::agent_status::last_exit_stderr;
use implementations::agent_status::last_turn_failed;
pub use implementations::agent_status::last_turn_stopped;
pub use implementations::agent_status::mention;
pub(crate) use implementations::cache::update_probe_cache;
pub use implementations::commands::*;
pub(crate) use implementations::connections::connected_factories;
use implementations::connections::note_ready;
use implementations::connections::open_agent;
use implementations::connections::take_agent_sessions;
use implementations::connections::with_pending;
pub use implementations::effort::DEFAULT_EFFORT;
use implementations::effort::session_effort;
pub use implementations::limit_labels::limit_level;
pub use implementations::limit_labels::percent;
pub use implementations::limit_labels::resets_in;
pub use implementations::limit_labels::shorten;
pub use implementations::limit_labels::spent_until;
pub use implementations::registration::AddSelectionToClaude;
pub use implementations::registration::CheckAgain;
pub use implementations::registration::CloseSession;
pub use implementations::registration::INSTALL_COMMANDS;
pub use implementations::registration::Interrupt;
pub use implementations::registration::NewSession;
pub use implementations::registration::OpenInTerminal;
pub use implementations::registration::RenameSession;
pub use implementations::registration::ResumeSession;
pub use implementations::registration::SignIn;
pub use implementations::registration::ToggleClaude;
pub use implementations::registration::enabled;
pub use implementations::registration::init;
use implementations::usage_limits::latest_limits_entry_for;
pub use implementations::usage_limits::latest_limits_for;
pub use implementations::usage_limits::limits_for;
pub(crate) use implementations::usage_limits::report_limits_for;
use implementations::usage_limits::seed_cached_limits;
pub use structs::agent_runtime_state::AgentRuntimeState;
pub use structs::agent_store::AgentStore;
pub(crate) use structs::cached_agent::CachedAgent;
use structs::cached_limits::CachedLimits;
pub use structs::commit_agents::CommitAgents;
use structs::folder_state::FolderState;
pub use structs::latest_limits::LatestLimits;
pub(crate) use structs::probe_cache::ProbeCache;
pub use structs::ready_agents::ReadyAgents;
