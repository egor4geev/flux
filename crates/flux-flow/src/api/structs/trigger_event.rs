use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::{EventScope, EventSource, MediaAttachment};

/// An external or internal event fed into the flow engine.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerEvent {
    /// Globally unique event ID from the plugin/source (used for deduplication).
    pub event_id: String,
    /// Source plugin ID (`"flux.fluxgram"`, `"flux.yandex"`, `"flux.timer"`).
    pub plugin_id: String,
    /// Trigger ID declared by the plugin (`"new_message"`, `"summoned"`, `"board_task"`).
    pub trigger_id: String,
    /// Unix timestamp (seconds) when the event originally occurred.
    pub created_at_unix: u64,
    /// Who authored the event's text (Author vs OtherPerson vs System).
    pub source: EventSource,
    /// True when this event is an echo of Flux's or the user's own outgoing message/comment
    /// (filtered by anti-loop when `trigger.filter_self == true`).
    #[serde(default)]
    pub is_self_echo: bool,
    /// Identifier of the originating chat or task (e.g. `"telegram:-100123"`, `"tracker:FLUX-419"`).
    /// Used both for cooldown/coalescing fallback and for enforcing "autonomous reply only to
    /// the triggering chat or task".
    #[serde(default)]
    pub origin_target: Option<String>,
    /// Short non-sensitive label for UI / sanitized logs (e.g. `"FLUX-419"` or `"chat:-100123"`).
    /// Must NOT contain raw correspondence bodies.
    #[serde(default)]
    pub label: String,
    /// Structured event payload (kept encrypted when persisted, never written plaintext to logs).
    #[serde(default)]
    pub payload: Value,
    /// Which flows it may reach (plugin API 0.9); events from before it are open.
    #[serde(default)]
    pub scope: EventScope,
    /// Ephemeral image attachments carried in RAM only (plugin API 0.10): skipped on disk
    /// serialization so neither `flow-state.bin` nor `flow-runs.jsonl` ever stores raw images.
    #[serde(skip)]
    pub attachments: Vec<MediaAttachment>,
}
