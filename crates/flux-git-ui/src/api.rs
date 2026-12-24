//! What the Git windows hand the workspace and what the commit window needs from coding agents:
//! the store's events, the requests of the commit window and of a comparison, the Git window's tabs leaving or arriving,
//! and the changelist/commit-message contract for agent sessions.

/// The enums, one per file.
mod enums {
    pub(super) mod agent_session_state;
    pub(super) mod commit_panel_event;
    pub(super) mod commit_window_event;
    pub(super) mod compare_event;
    pub(super) mod git_window_event;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_changed_file;
    pub(super) mod agent_changelist;
}
/// The traits, one per file.
mod traits {
    pub(super) mod commit_agent_source;
}

pub use enums::agent_session_state::AgentSessionState;
pub use enums::commit_panel_event::CommitPanelEvent;
pub use enums::commit_window_event::CommitWindowEvent;
pub use enums::compare_event::CompareEvent;
pub use enums::git_window_event::GitWindowEvent;
pub use flux_git_store::GitEvent;
pub use structs::agent_changed_file::AgentChangedFile;
pub use structs::agent_changelist::AgentChangelist;
pub use traits::commit_agent_source::CommitAgentSource;
