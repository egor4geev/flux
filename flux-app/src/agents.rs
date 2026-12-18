//! Coding agents in a project window, from the sessions managed by `ClaudeStore` to the console and chat tabs.
//! Includes the message composer, transcripts, tools, proposed edits, session history and notifications.
//!
//! By layers: what other domains get (`api`), the actions (`actions`), state and decisions without a window
//! (`model`), the views (`ui`), and the agents' processes, the remote-work hub, Flux's tools and the system's
//! notifications (`services`).

/// The actions around the editor, the sessions, the composer, the console and the cards, and their key bindings.
pub(crate) mod actions;
/// The events of a session, the hub, a chat and the console, limits, drafts and attachments, open sessions.
pub(crate) mod api;
/// State and decisions: the hub of the window's sessions, a session, its status, the history, fix requests.
mod model {
    pub(crate) mod fix_request;
    pub(crate) mod history;
    pub(crate) mod session;
    pub(crate) mod status;
    pub(crate) mod store;
}
/// Views: the chat, its transcript, composer, cards and search, the console, a subagent's view, the turns'
/// buttons, a proposed edit's diff, the country check's status.
mod ui {
    pub(crate) mod agent_view;
    pub(crate) mod cards;
    pub(crate) mod chat;
    pub(crate) mod composer;
    pub(crate) mod console;
    pub(crate) mod proposal_diff;
    pub(crate) mod region_status;
    pub(crate) mod search;
    pub(crate) mod transcript;
    pub(crate) mod turns;
}
/// Outside the window: the remote-work hub (and its stand-in for scenarios), Flux's MCP tools, the system's
/// notifications.
mod services {
    pub(crate) mod hub;
    #[cfg(feature = "scenario")]
    pub(crate) mod hub_fake;
    pub(crate) mod system_notify;
    pub(crate) mod tools;
}

pub(crate) use model::store::*;
pub(crate) use model::{history, session, status};
#[cfg(feature = "scenario")]
pub(crate) use services::hub_fake;
pub(crate) use services::{hub, system_notify, tools};
pub(crate) use ui::proposal_diff as diff;
pub(crate) use ui::{
    agent_view, cards, chat, composer, console, region_status, search, transcript, turns,
};
