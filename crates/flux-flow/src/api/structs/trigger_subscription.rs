use serde_json::Value;

/// An active trigger subscription advertised to plugins so idle plugins emit nothing unless an
/// enabled flow actually listens to their trigger.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TriggerSubscription {
    pub plugin_id: String,
    pub trigger_id: String,
    pub settings: Value,
}
