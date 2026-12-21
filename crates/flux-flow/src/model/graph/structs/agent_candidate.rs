use serde::{Deserialize, Serialize};

use crate::model::graph::default_reserve_5h_pct;

/// One candidate agent in a [`QuotaRouterConfig`].
///
/// [`QuotaRouterConfig`]: crate::QuotaRouterConfig
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct AgentCandidate {
    /// Agent factory identifier (`"claude"`, `"gemini"`, …).
    pub agent_id: String,
    /// Reserve of the 5-hour quota window kept untouched for manual work (`0..=100`).
    /// For example, `reserve_5h_pct = 25` stops automation once 5h utilization reaches 75%.
    #[serde(default = "default_reserve_5h_pct")]
    pub reserve_5h_pct: u8,
    /// Optional reserve of the 7-day quota window (`0..=100`). `None` means don't gate on 7d.
    #[serde(default)]
    pub reserve_7d_pct: Option<u8>,
}
