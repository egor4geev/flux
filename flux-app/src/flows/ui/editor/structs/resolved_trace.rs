use std::collections::{HashMap, HashSet};

use flux_flow::{EdgeId, NodeId, RunId};

use crate::flows::ui::editor::NodeTraceBadge;

/// Unified trace overlay rendered on canvas nodes and wires.
#[derive(Debug, Clone)]
pub(in crate::flows::ui) struct ResolvedTrace {
    pub run_id: Option<RunId>,
    pub is_dry_run: bool,
    pub running: bool,
    pub selected_agent: Option<String>,
    pub nodes: HashMap<NodeId, NodeTraceBadge>,
    pub edges: HashSet<EdgeId>,
}
