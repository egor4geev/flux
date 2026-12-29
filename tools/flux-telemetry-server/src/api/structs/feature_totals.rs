use serde::{Deserialize, Serialize};

use super::agent_totals::AgentTotals;
use super::board_totals::BoardTotals;
use super::error_totals::ErrorTotals;
use super::flow_totals::FlowTotals;
use super::other_feature_totals::OtherFeatureTotals;

/// Aggregated feature and stability event totals over a window.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FeatureTotals {
    pub git: crate::api::GitTotals,
    pub run_test_dap: crate::api::RunTestDapTotals,
    pub agents: AgentTotals,
    pub boards: BoardTotals,
    pub flows: FlowTotals,
    pub other: OtherFeatureTotals,
    pub errors: ErrorTotals,
}
