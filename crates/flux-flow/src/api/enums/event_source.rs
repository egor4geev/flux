use serde::{Deserialize, Serialize};

/// Who originated the text/content carried by a [`TriggerEvent`].
/// Drives the foreign-text security rule (ADR-045).
///
/// [`TriggerEvent`]: crate::TriggerEvent
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventSource {
    /// Originated by the local Flux user themselves (e.g. own task on a board).
    Author,
    /// Contains text written by another person (Telegram chat message, Tracker comment by a colleague).
    /// Taints the entire run: either read-only or every outbound write requires human approval;
    /// autonomous code+push is never allowed.
    OtherPerson,
    /// Internal system trigger (timer, schedule) containing no external untrusted text.
    System,
}
