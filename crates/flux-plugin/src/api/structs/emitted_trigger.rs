//! A validated, sanitized trigger event emitted by a plugin.

use serde_json::Value;

use crate::api::{EventScope, MediaAttachment, TriggerSource};

/// A validated, sanitized trigger event emitted by a plugin.
#[derive(Debug, Clone, PartialEq)]
pub struct EmittedTrigger {
    pub plugin_id: String,
    pub trigger_id: String,
    /// Namespaced as `<plugin_id>:<event_id>` by Flux.
    pub event_id: String,
    /// Clamped by Flux according to the trigger's manifest `source` policy.
    pub source: TriggerSource,
    pub self_echo: bool,
    pub origin_target: Option<String>,
    pub label: String,
    pub payload: Value,
    /// Clamped to `<= now` by Flux.
    pub created_at_unix: u64,
    /// Set when the plugin exceeded its per-plugin rate limit; `flux-app` moves overflow to digest.
    pub rate_limited: bool,
    /// Which flows may receive it (API 0.9); `Bound` and `Private` always carry `origin_target`.
    pub scope: EventScope,
    /// Ephemeral RAM-only image attachments (API 0.10, e.g. photo or video-note storyboard).
    pub attachments: Vec<MediaAttachment>,
}
