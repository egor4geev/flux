//! Claude Code in the window (stage 9, wiki ADR-030): the hub of the window's Claude sessions.
//! It finds `claude` and checks the sign-in, starts and closes sessions, reports the subscription's
//! limits (one value for all windows, [`LatestLimits`]), and tells the window what needs it: a
//! question for the user, an edit to show in a diff tab, files Claude changed, a session that
//! finished or failed.
//!
//! A session's chat lives in an editor tab ([`crate::agents::chat`]); the console in the left island
//! ([`crate::agents::console`]) lists the sessions (part «Пульт Claude»). Closing a chat's tab doesn't
//! end its session: one that works or waits for the user goes on, an idle one is unloaded — its
//! process stops, the console keeps it, opening it resumes it. Keys, as the Claude Code plugin for
//! JetBrains IDEs: ⌘Esc focuses the console or goes back to the last chat, ⌥⌘K puts the selection
//! into the message.

/// Enums, one per file.
mod enums {
    pub(super) mod activity;
    pub(super) mod cli_state;
    pub(super) mod console_item;
}
/// Structs, one per file.
mod structs {
    pub(super) mod agent_runtime_state;
    pub(super) mod cached_agent;
    pub(super) mod claude_store;
    pub(super) mod latest_limits;
    pub(super) mod probe_cache;
    pub(super) mod ready_agents;
}
/// Methods, trait implementations and free functions.
mod implementations {
    mod agent_runtime_state;
    pub(super) mod agent_status;
    pub(super) mod cache;
    mod cached_agent;
    mod claude_store;
    mod cli_state;
    pub(super) mod commands;
    pub(super) mod connections;
    pub(super) mod effort;
    mod latest_limits;
    pub(super) mod limit_labels;
    mod ready_agents;
    pub(super) mod registration;
    pub(super) mod usage_limits;
}

pub(crate) use crate::agents::actions::{
    NewSessionWithAgent, ShowExitDetails, ShowSession, TypeInTerminal,
};
pub(crate) use crate::agents::api::{ClaudeStoreEvent, LimitLevel};
pub use enums::activity::Activity;
pub use enums::cli_state::CliState;
pub use enums::console_item::ConsoleItem;
pub use implementations::agent_status::attention_title_for;
pub use implementations::agent_status::git_bash_note;
use implementations::agent_status::last_turn_failed;
pub use implementations::agent_status::mention;
pub(crate) use implementations::agent_status::probe_agent;
pub(crate) use implementations::cache::cached_agent_state;
use implementations::cache::load_probe_cache;
use implementations::cache::save_cached_limits;
use implementations::cache::save_probe_state;
pub use implementations::commands::*;
pub(crate) use implementations::connections::connected_factories;
use implementations::connections::note_ready;
use implementations::connections::open_agent;
use implementations::connections::take_agent_sessions;
use implementations::connections::with_pending;
pub(crate) use implementations::effort::DEFAULT_EFFORT;
use implementations::effort::session_effort;
pub use implementations::limit_labels::limit_level;
pub use implementations::limit_labels::percent;
pub use implementations::limit_labels::resets_in;
pub use implementations::limit_labels::shorten;
pub(crate) use implementations::registration::AddSelectionToClaude;
pub(crate) use implementations::registration::CheckAgain;
pub(crate) use implementations::registration::CloseSession;
pub use implementations::registration::INSTALL_COMMANDS;
pub(crate) use implementations::registration::Interrupt;
pub(crate) use implementations::registration::NewSession;
pub(crate) use implementations::registration::OpenInTerminal;
pub(crate) use implementations::registration::OpenSettings;
pub(crate) use implementations::registration::RenameSession;
pub(crate) use implementations::registration::ResumeSession;
pub(crate) use implementations::registration::SignIn;
pub(crate) use implementations::registration::ToggleClaude;
pub use implementations::registration::enabled;
pub use implementations::registration::init;
pub(crate) use implementations::usage_limits::latest_limits_for;
pub use implementations::usage_limits::limits_for;
pub(crate) use implementations::usage_limits::report_limits_for;
use implementations::usage_limits::seed_cached_limits;
pub use structs::agent_runtime_state::AgentRuntimeState;
use structs::cached_agent::CachedAgent;
pub use structs::claude_store::ClaudeStore;
pub(crate) use structs::latest_limits::LatestLimits;
use structs::probe_cache::ProbeCache;
pub(crate) use structs::ready_agents::ReadyAgents;
