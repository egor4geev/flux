//! An active trigger subscription advertised to a plugin.

/// An active trigger subscription advertised to a plugin.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerSub {
    pub trigger_id: String,
    pub settings: String,
}
