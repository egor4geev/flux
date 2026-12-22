use serde::{Deserialize, Serialize};

use crate::api::{
    AgentNodeConfig, ApprovalConfig, FluxOpConfig, GuardConfig, PluginActionConfig,
    QuotaRouterConfig, TriggerConfig,
};

/// Concrete node behavior.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum NodeKind {
    Trigger(TriggerConfig),
    Guard(GuardConfig),
    QuotaRouter(QuotaRouterConfig),
    Agent(AgentNodeConfig),
    Approval(ApprovalConfig),
    PluginAction(PluginActionConfig),
    FluxOp(FluxOpConfig),
}
