//! Claude for remote work (API 0.6): what a plugin with the `claude-remote` permission sees of
//! Flux's Claude sessions — all of them, in every window, the unloaded ones of the pult too — and
//! what it may do with them, as plain values between the host (the WIT's `claude-remote`
//! interface) and the app (`flux-app/src/agents/hub.rs`).
//!
//! - A plugin's call goes to the app as [`HostCall::Claude`](crate::runtime::HostCall) — from a
//!   window's instance and from the service alike — and gets one [`RemoteReply`].
//! - What happens in the sessions comes to the instances that watch ([`RemoteCall::Watch`]) as
//!   [`RemoteEvent`]s: the app posts them with [`broadcast`], and a plugin's own pult action with
//!   [`send_to`].
//!
//! The watchers are kept here: an instance joins with `watch(true)` and leaves with `watch(false)`
//! or when its store is gone (its thread ended); the events reach it straight in its queue, as
//! the services' messages do ([`crate::model::services`]), converted to the WIT's `claude-…` and
//! `system-changed` events.
//!
//! Sessions are named by the CLI's session id (a UUID, the name of the session's transcript file):
//! Flux gives a new session its id before the process starts (`--session-id`), so the id holds from
//! the first moment, across unloading and Flux's restarts.

/// The structs, one per file.
mod structs {
    pub(super) mod image_target;
    pub(super) mod watch;
    pub(super) mod watcher;
}
/// The code: the types' methods and trait impls (named as their files) and the functions.
mod implementations {
    pub(super) mod default_agent;
    pub(super) mod event_watchers;
    mod image_target;
    pub(super) mod watch;
}

pub(crate) use implementations::default_agent::reaches_v06;
pub use implementations::default_agent::set_default_agent;
pub use implementations::event_watchers::broadcast;
pub use implementations::event_watchers::send_to;
pub(crate) use implementations::event_watchers::watch;
pub use implementations::event_watchers::watching;
pub use structs::image_target::ImageTarget;
pub(crate) use structs::watch::Watch;

use implementations::event_watchers::watchers;
use structs::watcher::Watcher;

pub use crate::api::{
    AgentInfo, AgentRegion, AgentsCall, AgentsReply, AwakeMode, Limits, NewSession,
    PermissionRequest, RegionState, RemoteAnswer, RemoteCall, RemoteContext, RemoteEvent,
    RemoteImage, RemoteMode, RemoteProject, RemoteQuestion, RemoteReply, RemoteRequest,
    RemoteSession, RemoteSteps, RequestKind, RollbackCheck, SessionState, SystemEvent, SystemState,
    TranscriptItem, TurnFile, TurnSummary, UsageGroup,
};
