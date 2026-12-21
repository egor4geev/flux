use serde::{Deserialize, Serialize};

use crate::model::security::ApprovedDraftGrant;

/// Security context carried monotonically through a single flow run.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RunSecurityContext {
    /// True once any foreign-authored text has entered this run. Never cleared.
    pub tainted_by_foreign_text: bool,
    /// True once any node in this run has executed with code-writing capability.
    pub did_write_code: bool,
    /// Whether the user explicitly confirmed full-autonomy mode on this flow.
    pub flow_full_autonomy_confirmed: bool,
    /// Originating plugin ID from the trigger event (e.g. `"flux.fluxgram"`).
    /// Compared strictly alongside [`origin_target`] so an event from plugin A can never
    /// authorize an autonomous action on plugin B.
    #[serde(default)]
    pub origin_plugin_id: Option<String>,
    /// Originating chat or task ID from the trigger event in the exact form the plugin's tools
    /// accept (e.g. `"1:-100123"` for FluxGram or `"FLUX-412"` for Tracker).
    pub origin_target: Option<String>,
    /// Set when an explicit `Approval` node was approved by a human, cleared as soon as any
    /// subsequent `Agent` node runs (preventing post-approval mutation from bypassing review).
    pub human_approved_draft: Option<ApprovedDraftGrant>,
}
