use serde::{Deserialize, Serialize};

use crate::api::ApprovalMode;
use crate::api::implementations::defaults::{default_body_template, default_true};

/// Explicit human approval gate node.
/// Emits `"approved"` when approved (with possibly edited draft text) or `"rejected"` when declined.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ApprovalConfig {
    #[serde(default)]
    pub mode: ApprovalMode,
    /// Short card title template (e.g. `"Reply in Telegram"`).
    #[serde(default)]
    pub title_template: String,
    /// Human-readable channel/source template (e.g. `"FluxGram · {{trigger.chat}}"`).
    #[serde(default)]
    pub channel_template: String,
    /// Target identifier template (e.g. `"{{trigger.chat_id}}"` or `"{{trigger.task.key}}"`).
    #[serde(default)]
    pub target_template: String,
    /// Draft body template (e.g. `"{{last.text}}"`).
    #[serde(default = "default_body_template")]
    pub body_template: String,
    /// Whether the user can edit the draft before approving.
    #[serde(default = "default_true")]
    pub allow_edit: bool,
}
