use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::PausePolicy;
use crate::api::implementations::defaults::{
    default_out_port, default_stale_after_secs, default_true,
};

/// Trigger node: matches an incoming event from a plugin (`flux.fluxgram`, `flux.yandex`, …) or
/// built-in Flux timer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TriggerConfig {
    /// Plugin ID (`"flux.fluxgram"`, `"flux.yandex"`, `"flux.timer"`).
    pub plugin_id: String,
    /// Trigger ID declared in the plugin manifest (`"new_message"`, `"summoned"`, `"board_task"`).
    pub trigger_id: String,
    /// Plugin-specific trigger settings (e.g. queue filter, board ID, poll interval).
    #[serde(default)]
    pub settings: Value,
    /// Reject own echoes to prevent feedback loops (default `true`).
    #[serde(default = "default_true")]
    pub filter_self: bool,
    /// Events older than this when received go to the "While Flux was closed" digest instead of
    /// auto-running (default 30 minutes). `0` disables the stale check.
    #[serde(default = "default_stale_after_secs")]
    pub stale_after_secs: u64,
    /// Dot path inside payload used to coalesce queued events & track cooldown/streak
    /// (e.g. `"chat_id"`, `"task.key"`). Falls back to `event.origin_target` or `flow_id`.
    #[serde(default)]
    pub coalesce_key_path: Option<String>,
    /// Pause queue behavior for runs started by this trigger.
    #[serde(default)]
    pub pause_policy: PausePolicy,
    /// Output port emitted when the trigger fires (default `"out"`).
    #[serde(default = "default_out_port")]
    pub output_port: String,
}
