use serde::{Deserialize, Serialize};
use serde_json::Value;

use crate::api::ApprovalMode;
use crate::api::implementations::defaults::default_done_port;

/// Invokes an existing plugin `[[tools]]` action (API 0.5/0.8).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PluginActionConfig {
    pub plugin_id: String,
    pub tool_name: String,
    /// JSON value whose string leaves are rendered with `{{variable}}` interpolation.
    #[serde(default)]
    pub arguments_template: Value,
    /// Mirrors `write = true` from the plugin manifest (drives approval & foreign-text rules).
    #[serde(default)]
    pub write: bool,
    /// Default `RequireApproval` for write actions; can be toggled to `FullAutonomy`.
    #[serde(default)]
    pub approval: ApprovalMode,
    /// Destination identifier template (chat ID or task key) used as display metadata and verified
    /// against actual tool arguments for the foreign-text rule.
    #[serde(default)]
    pub target_template: Option<String>,
    /// Argument key inside `arguments_template` that holds the actual destination sent to the
    /// plugin tool (e.g. `"chat"` for `flux.fluxgram::send_message`, `"key"` for
    /// `flux.yandex::add_comment`). The foreign-text security rule always verifies the actual
    /// rendered argument, never trusting `target_template` alone.
    #[serde(default)]
    pub target_arg_field: Option<String>,
    /// Optional human-readable channel template for approval cards.
    #[serde(default)]
    pub channel_template: Option<String>,
    /// Optional draft text field inside `arguments_template` that can be edited on approval
    /// (e.g. `"text"` for `flux.fluxgram::send_message` or `flux.yandex::add_comment`).
    #[serde(default)]
    pub draft_field: Option<String>,
    /// Output port emitted on completion (default `"done"`).
    #[serde(default = "default_done_port")]
    pub output_port: String,
}
