use serde::{Deserialize, Serialize};

use crate::api::WorkKind;

/// Optional route mapping inside a [`QuotaRouterConfig`] so one router can feed distinct branches
/// (e.g. Tracker board → `"code"`, FluxGram message → `"chat"`).
///
/// [`QuotaRouterConfig`]: crate::QuotaRouterConfig
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct QuotaRouteBranch {
    pub trigger_id: String,
    pub output_port: String,
    #[serde(default)]
    pub work_kind: WorkKind,
}
