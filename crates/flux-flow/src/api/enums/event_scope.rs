use serde::{Deserialize, Serialize};

/// Which flows an event may reach (plugin API 0.9, `event-scope`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum EventScope {
    /// Every enabled flow listening to the trigger (and passing its settings filter).
    #[default]
    Open,
    /// Only flows whose trigger `settings.filter` names the event's `origin_target`.
    Bound,
    /// As [`EventScope::Bound`], and the run is private: no step data, no digest, no
    /// notifications, approvals go to the plugin instead of the Pulse.
    Private,
}
