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

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, OnceLock};

use crate::runtime::EventSender;

pub use crate::api::{
    AgentInfo, AgentRegion, AgentsCall, AgentsReply, AwakeMode, Limits, NewSession,
    PermissionRequest, RegionState, RemoteAnswer, RemoteCall, RemoteContext, RemoteEvent,
    RemoteImage, RemoteMode, RemoteProject, RemoteQuestion, RemoteReply, RemoteRequest,
    RemoteSession, RemoteSteps, RequestKind, RollbackCheck, SessionState, SystemEvent, SystemState,
    TranscriptItem, TurnFile, TurnSummary, UsageGroup,
};

/// Posts an event to every instance that watches (`RemoteCall::Watch(true)`), of any plugin with
/// the `claude-remote` permission. Called by the app from any thread; it doesn't wait for the
/// plugins. An [`RemoteEvent::Action`] goes only through [`send_to`]: here it is dropped.
pub fn broadcast(event: RemoteEvent) {
    let Some(event) = crate::host::claude_remote::broadcast_event(event) else {
        return;
    };
    for watcher in watchers().lock().unwrap().iter() {
        watcher.events.send(event.clone());
    }
}

/// Posts an event to the watching instances of one plugin: its own pult action.
pub fn send_to(plugin: &str, event: RemoteEvent) {
    let Some(event) = crate::host::claude_remote::event(event) else {
        return;
    };
    for watcher in watchers().lock().unwrap().iter() {
        if &*watcher.plugin == plugin {
            watcher.events.send(event.clone());
        }
    }
}

/// Some instance watches: the app may skip following what nobody hears (the text as it is
/// written).
pub fn watching() -> bool {
    !watchers().lock().unwrap().is_empty()
}

// --- The default agent ---

/// The default agent's id as the app last told it ([`set_default_agent`]); `None` — not told
/// yet, or no agent is enabled.
fn default_agent() -> &'static Mutex<Option<String>> {
    static DEFAULT: OnceLock<Mutex<Option<String>>> = OnceLock::new();
    DEFAULT.get_or_init(Default::default)
}

/// The app tells which agent is the default one (`None` — no agent is enabled). A plugin built
/// for 0.6 knows one agent, "Claude": the default one, as its `limits()` and `region()` answer —
/// so the other agents' limits and country checks don't reach it as Claude's.
pub fn set_default_agent(agent: Option<&str>) {
    *default_agent().lock().unwrap() = agent.map(str::to_string);
}

/// Whether an event about `agent`'s limits or country check reaches a plugin built for 0.6.
pub(crate) fn reaches_v06(agent: &str) -> bool {
    is_default_or_unknown(agent, default_agent().lock().unwrap().as_deref())
}

/// The default agent's events only; every agent's while there is no default to tell them by.
fn is_default_or_unknown(agent: &str, default: Option<&str>) -> bool {
    default.is_none_or(|default| default == agent)
}

#[cfg(test)]
#[test]
fn only_the_default_agent_speaks_for_claude_to_0_6() {
    assert!(is_default_or_unknown("gemini", None));
    assert!(is_default_or_unknown("claude", Some("claude")));
    assert!(!is_default_or_unknown("gemini", Some("claude")));
}

// --- The watchers ---

/// The instances that watch, in the order they began. Only a plugin built for 0.6 or later with
/// the `claude-remote` permission can join: the host checks the permission, and an older plugin
/// has no `watch` to call.
fn watchers() -> &'static Mutex<Vec<Watcher>> {
    static WATCHERS: OnceLock<Mutex<Vec<Watcher>>> = OnceLock::new();
    WATCHERS.get_or_init(Default::default)
}

/// A watching instance's queue; the token tells it from another instance of the same plugin.
struct Watcher {
    token: u64,
    plugin: Arc<str>,
    events: EventSender,
}

/// An instance's place among the watchers: it leaves when dropped — `watch(false)`, or the
/// instance's store is gone (its thread ended, or it started again on a new project and has to
/// watch again).
pub(crate) struct Watch {
    token: u64,
}

/// The instance begins to watch.
pub(crate) fn watch(plugin: &Arc<str>, events: &EventSender) -> Watch {
    static TOKENS: AtomicU64 = AtomicU64::new(1);
    let token = TOKENS.fetch_add(1, Ordering::Relaxed);
    watchers().lock().unwrap().push(Watcher {
        token,
        plugin: plugin.clone(),
        events: events.clone(),
    });
    Watch { token }
}

impl Drop for Watch {
    fn drop(&mut self) {
        watchers()
            .lock()
            .unwrap()
            .retain(|watcher| watcher.token != self.token);
    }
}
