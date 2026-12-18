//! Declarative workflow graph model (`flows/*.json`, `project-groups.json`).
//!
//! A [`Flow`] is pure JSON data: nodes, directed edges by port name, visual canvas zones, layout
//! coordinates, and project scope. It is validated before execution to reject cycles, missing
//! endpoints, and duplicate identifiers.

/// The enums, one per file.
mod enums {
    pub(super) mod validation_error;
}
/// The structs, one per file.
mod structs {
    pub(super) mod agent_candidate;
    pub(super) mod edge_id;
    pub(super) mod flow;
    pub(super) mod flow_id;
    pub(super) mod node;
    pub(super) mod node_id;
    pub(super) mod project_group;
    pub(super) mod project_route_rule;
    pub(super) mod quiet_hours;
    pub(super) mod quota_route_branch;
}
/// The code: the methods and conversions of the types above (named as their files) and the check
/// of identifiers used as file names.
mod implementations {
    pub(super) mod agent_candidate;
    mod edge_id;
    pub(super) mod flow;
    mod flow_id;
    pub(super) mod identifier_check;
    mod node_id;
    mod project_group;
    mod project_route_rule;
    mod quiet_hours;
    mod validation_error;
}

pub use crate::api::{
    AgentNodeConfig, AgentSelection, ApprovalConfig, ApprovalMode, Condition, Edge, FlowScope,
    FluxOpConfig, GuardConfig, LayoutPoint, NodeKind, PausePolicy, PluginActionConfig,
    ProjectEntry, QuotaRouterConfig, SandboxProfile, TriggerConfig, WorkKind, Zone, ZoneTone,
};
pub use enums::validation_error::ValidationError;
use implementations::agent_candidate::default_reserve_5h_pct;
use implementations::flow::default_schema_version;
pub use implementations::flow::{
    DEFAULT_PAUSE_WAIT_SECS, DEFAULT_PROTECTED_BRANCHES, DEFAULT_STALE_AFTER_SECS,
    FLOW_SCHEMA_VERSION,
};
pub use implementations::identifier_check::is_safe_identifier;
pub use structs::agent_candidate::AgentCandidate;
pub use structs::edge_id::EdgeId;
pub use structs::flow::Flow;
pub use structs::flow_id::FlowId;
pub use structs::node::Node;
pub use structs::node_id::NodeId;
pub use structs::project_group::ProjectGroup;
pub use structs::project_route_rule::ProjectRouteRule;
pub use structs::quiet_hours::QuietHours;
pub use structs::quota_route_branch::QuotaRouteBranch;
