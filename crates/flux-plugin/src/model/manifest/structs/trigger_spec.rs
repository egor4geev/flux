use serde::Deserialize;

use crate::model::manifest::TriggerSourceSpec;

/// An automation trigger declared in `flux-plugin.toml` (`[[triggers]]`, API 0.8).
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "kebab-case", deny_unknown_fields)]
pub struct TriggerSpec {
    /// Lowercase letters, digits, dashes, or underscores: "new-message", "summoned".
    pub id: String,
    /// Display title (translated by the plugin's locales).
    pub title: String,
    /// Short description shown in the Automations builder (translated by the plugin's locales).
    #[serde(default)]
    pub description: String,
    /// Named icon or SVG in the plugin's folder; none — the plugin's icon.
    pub icon: Option<String>,
    /// Author/foreign-text source policy enforced by Flux (defaults to `other-person`).
    #[serde(default)]
    pub source: TriggerSourceSpec,
    /// Optional JSON schema file in the plugin's folder describing trigger node settings.
    pub settings_schema: Option<String>,
    /// Optional JSON schema file in the plugin's folder describing emitted payload fields.
    pub payload_schema: Option<String>,
    /// The payload field that holds the event's target, the same value as its `origin-target`
    /// (API 0.9): `"chat"`. Flux's picker binds a flow to chosen targets by writing
    /// `settings.filter[<target-field>]`.
    pub target_field: Option<String>,
    /// The picker's label (API 0.9, translated by the plugin's locales): "Chat".
    pub target_title: Option<String>,
}
