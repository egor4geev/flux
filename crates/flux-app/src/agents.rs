//! Coding agents in a project window, from the sessions managed by `ClaudeStore` to the console and chat tabs.
//! Includes the message composer, transcripts, tools, proposed edits, session history and notifications.

pub(crate) mod store;

pub(crate) mod actions;
pub(crate) mod agent_view;
pub(crate) mod cards;
pub(crate) mod chat;
pub(crate) mod composer;
pub(crate) mod console;
pub(crate) mod diff;
pub(crate) mod history;
pub(crate) mod hub;
#[cfg(feature = "scenario")]
pub(crate) mod hub_fake;
pub(crate) mod search;
pub(crate) mod session;
pub(crate) mod status;
pub(crate) mod tools;
pub(crate) mod transcript;
pub(crate) mod turns;

pub(crate) mod region_status;
pub(crate) mod system_notify;

pub(crate) use store::*;
