//! Automations (API 0.8, ADR-045):
//!
//! - Plugins declaring `[[triggers]]` in `flux-plugin.toml` emit events with [`emit`] and inspect
//!   active subscriptions with [`subscriptions`] (plus `Event::TriggersChanged`) so idle plugins
//!   emit nothing when no enabled flow listens.
//! - Plugins with the `automations` permission watch and control automations remotely ([`watch`],
//!   [`unwatch`], [`status`], [`set_flow_enabled`], [`set_kill_switch`], [`resolve_approval`],
//!   [`process_digest`], [`dismiss_digest`]). All mutating calls are post-only and return
//!   immediately without waiting for workflow execution.
//! - API 0.9: a flow binds chosen targets — its trigger's `settings.filter[<target-field>]` names
//!   them (`target-field` / `target-title` on `[[triggers]]`). An event's [`EventScope`] says
//!   which flows it may reach ([`Trigger::scope`], [`emit_scoped`]): `Open` — every listening
//!   flow, `Bound` — only flows that name its target, `Private` — those, and Flux shows nothing
//!   of the run but its label, while its approvals come to the plugin as
//!   `Event::FlowApproval` (resolve them with [`resolve_approval`], no permission needed).
//!   [`set_targets`] offers the plugin's targets to the pickers.

pub use crate::host::automation::{
    ApprovalAction, ApprovalItem, AutomationTarget, DigestItem, EngineStatus, EventScope,
    EventSource, FlowInfo, FlowNotice, MediaAttachment, NoticeKind, TriggerEvent,
    TriggerSubscription,
};

use serde::Serialize;

use crate::host::automation as host;

/// Builder for emitting a declared trigger event ([`emit`], [`emit_scoped`],
/// [`emit_scoped_with_media`]).
#[derive(Debug, Clone)]
pub struct Trigger(TriggerEvent, EventScope, Vec<MediaAttachment>);

impl Trigger {
    /// Creates an event for `trigger_id` (declared in `[[triggers]]`) with unique `event_id`.
    pub fn new(trigger_id: &str, event_id: &str) -> Self {
        Self(
            TriggerEvent {
                trigger_id: trigger_id.to_string(),
                event_id: event_id.to_string(),
                source: EventSource::OtherPerson,
                self_echo: false,
                origin_target: None,
                label: None,
                payload: "{}".to_string(),
                created_at_unix: None,
            },
            EventScope::Open,
            Vec::new(),
        )
    }

    /// Sets the event's reported source (Flux still enforces the trigger's manifest `source`).
    pub fn source(mut self, source: EventSource) -> Self {
        self.0.source = source;
        self
    }

    /// Marks the event as an echo of the user's or Flux's own action (for anti-loop filtering).
    pub fn self_echo(mut self, self_echo: bool) -> Self {
        self.0.self_echo = self_echo;
        self
    }

    /// Sets the exact target identifier in the form this plugin's tools accept (e.g. `"1:-100"`
    /// or `"DE-1569"`).
    pub fn origin_target(mut self, target: &str) -> Self {
        self.0.origin_target = Some(target.to_string());
        self
    }

    /// Short human-readable label for logs and digests.
    pub fn label(mut self, label: &str) -> Self {
        self.0.label = Some(label.to_string());
        self
    }

    /// Sets the JSON payload object from any serializable value.
    pub fn payload<T: Serialize + ?Sized>(mut self, value: &T) -> Self {
        if let Ok(json) = serde_json::to_string(value) {
            self.0.payload = json;
        }
        self
    }

    /// Sets the raw JSON payload string.
    pub fn payload_json(mut self, json: &str) -> Self {
        self.0.payload = json.to_string();
        self
    }

    /// Sets the real timestamp when the event occurred (seconds since UNIX epoch).
    pub fn created_at(mut self, unix_secs: u64) -> Self {
        self.0.created_at_unix = Some(unix_secs);
        self
    }

    /// Which flows may receive the event (API 0.9; `Open` by default). `Bound` and `Private`
    /// need [`Trigger::origin_target`].
    pub fn scope(mut self, scope: EventScope) -> Self {
        self.1 = scope;
        self
    }

    /// Attaches an ephemeral RAM-only image (photo or video-note storyboard, API 0.10).
    pub fn attach_image(mut self, media_type: &str, data: Vec<u8>, caption: Option<&str>) -> Self {
        self.2.push(MediaAttachment {
            media_type: media_type.to_string(),
            data,
            caption: caption.map(str::to_string),
        });
        self
    }

    /// Emits the event into Flux's automation engine (post-only).
    pub fn emit(&self) -> Result<(), String> {
        if self.2.is_empty() {
            host::emit_scoped(&self.0, self.1)
        } else {
            host::emit_scoped_with_media(&self.0, self.1, &self.2)
        }
    }
}

/// Emits a raw [`TriggerEvent`] into Flux's automation engine (post-only).
pub fn emit(event: &TriggerEvent) -> Result<(), String> {
    host::emit(event)
}

/// Emits a raw [`TriggerEvent`] with a scope (API 0.9, post-only).
pub fn emit_scoped(event: &TriggerEvent, scope: EventScope) -> Result<(), String> {
    host::emit_scoped(event, scope)
}

/// Emits a raw [`TriggerEvent`] with a scope and RAM-only image attachments (API 0.10, post-only).
pub fn emit_scoped_with_media(
    event: &TriggerEvent,
    scope: EventScope,
    attachments: &[MediaAttachment],
) -> Result<(), String> {
    host::emit_scoped_with_media(event, scope, attachments)
}

/// Replaces the targets (chats, tasks) the plugin offers to the Automations window's pickers
/// (API 0.9). Flux keeps them in memory only, until the instance stops; call again whenever they
/// change.
pub fn set_targets(targets: &[AutomationTarget]) {
    host::set_targets(targets)
}

/// Returns the currently active trigger subscriptions for this plugin.
pub fn subscriptions() -> Vec<TriggerSubscription> {
    host::subscriptions()
}

/// Returns `true` if any enabled flow is currently subscribed to `trigger_id`.
pub fn is_subscribed(subs: &[TriggerSubscription], trigger_id: &str) -> bool {
    subs.iter().any(|sub| sub.trigger_id == trigger_id)
}

/// Starts receiving remote automation events (`automations` permission).
pub fn watch() -> Result<(), String> {
    host::watch(true)
}

/// Stops receiving remote automation events.
pub fn unwatch() -> Result<(), String> {
    host::watch(false)
}

/// Fetches a point-in-time snapshot of configured flows, approvals, and digest.
pub fn status() -> Result<EngineStatus, String> {
    host::status()
}

/// Enables or disables a flow (post-only; never confirms full autonomy).
pub fn set_flow_enabled(flow_id: &str, enabled: bool) -> Result<(), String> {
    host::set_flow_enabled(flow_id, enabled)
}

/// Activates or clears the global "Stop all" kill switch (post-only).
pub fn set_kill_switch(active: bool) -> Result<(), String> {
    host::set_kill_switch(active)
}

/// Resolves a pending approval card (post-only): any with the `automations` permission, or a
/// private approval Flux delivered to this plugin (API 0.9).
pub fn resolve_approval(approval_id: &str, action: &ApprovalAction) -> Result<(), String> {
    host::resolve_approval(approval_id, action)
}

/// Triggers processing of a digest entry ("Process" / "Разобрать"; post-only).
pub fn process_digest(digest_id: &str) -> Result<(), String> {
    host::process_digest(digest_id)
}

/// Dismisses a digest entry (post-only).
pub fn dismiss_digest(digest_id: &str) -> Result<(), String> {
    host::dismiss_digest(digest_id)
}
