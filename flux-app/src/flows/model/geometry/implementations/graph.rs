use std::collections::{HashSet, VecDeque};

use flux_flow::{Edge, EdgeId, Flow, Node, NodeId, NodeKind};

use crate::flows::model::geometry::{ConnectReject, NODE_WIDTH};

// --- Graph editing, validation, and auto-layout (Part 3b) ---

/// Generates a unique safe [`NodeId`] in `flow` with prefix `base` (e.g. `"agent-2"`),
/// monotonically advancing past existing numeric suffixes so deleted intermediate IDs aren't
/// immediately reused over stale run traces.
pub(crate) fn unique_node_id(flow: &Flow, base: &str) -> NodeId {
    let clean: String = base
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || matches!(c, '-' | '_') {
                c.to_ascii_lowercase()
            } else {
                '-'
            }
        })
        .collect();
    let stem = clean.trim_matches('-');
    let stem = if stem.is_empty() { "node" } else { stem };
    let prefix = format!("{stem}-");
    let mut max_suffix = 1usize;
    let mut has_stem_or_prefixed = false;
    for node in &flow.nodes {
        let id = node.id.as_str();
        if id == stem {
            has_stem_or_prefixed = true;
        } else if let Some(rest) = id.strip_prefix(&prefix)
            && let Ok(num) = rest.parse::<usize>()
        {
            has_stem_or_prefixed = true;
            max_suffix = max_suffix.max(num);
        }
    }
    if !has_stem_or_prefixed {
        return NodeId::from(stem);
    }
    let mut n = max_suffix.saturating_add(1);
    loop {
        let candidate = NodeId::new(format!("{stem}-{n}"));
        if flow.node(&candidate).is_none() {
            return candidate;
        }
        n += 1;
    }
}

/// Generates a unique safe [`EdgeId`] in `flow` with prefix `base` (e.g. `"e-6"`),
/// advancing past existing numeric suffixes so deleted edge IDs aren't reused onto new wires.
pub(crate) fn unique_edge_id(flow: &Flow, base: &str) -> EdgeId {
    let prefix = format!("{base}-");
    let mut max_suffix = flow.edges.len();
    for edge in &flow.edges {
        let id = edge.id.as_str();
        let rest = id.strip_prefix(&prefix).or_else(|| id.strip_prefix(base));
        if let Some(rest) = rest
            && let Ok(num) = rest.parse::<usize>()
        {
            max_suffix = max_suffix.max(num);
        }
    }
    let mut n = max_suffix.saturating_add(1);
    loop {
        let candidate = EdgeId::new(format!("{base}-{n}"));
        if !flow.edges.iter().any(|e| e.id == candidate) {
            return candidate;
        }
        n += 1;
    }
}

/// Primary output port name of `node`, used when auto-wiring or inserting a node into a wire.
pub(crate) fn primary_output_port(node: &Node) -> String {
    match &node.kind {
        NodeKind::Trigger(cfg) => cfg.output_port.clone(),
        NodeKind::Guard(_) => "pass".to_string(),
        NodeKind::QuotaRouter(cfg) => cfg
            .routes
            .first()
            .map(|r| r.output_port.clone())
            .unwrap_or_else(|| cfg.ok_port.clone()),
        NodeKind::Agent(cfg) => cfg
            .branches
            .first()
            .cloned()
            .unwrap_or_else(|| cfg.default_port.clone()),
        NodeKind::Approval(_) => "approved".to_string(),
        NodeKind::PluginAction(cfg) => cfg.output_port.clone(),
        NodeKind::FluxOp(_) => "ok".to_string(),
    }
}

/// Returns `true` if adding directed edge `from → to` would introduce a cycle into `flow`.
pub(crate) fn would_create_cycle(flow: &Flow, from: &NodeId, to: &NodeId) -> bool {
    if from == to {
        return true;
    }
    let mut visited = HashSet::new();
    let mut queue = VecDeque::new();
    visited.insert(to.clone());
    queue.push_back(to.clone());
    while let Some(cur) = queue.pop_front() {
        for edge in &flow.edges {
            if edge.from == cur {
                if &edge.to == from {
                    return true;
                }
                if visited.insert(edge.to.clone()) {
                    queue.push_back(edge.to.clone());
                }
            }
        }
    }
    false
}

/// Validates whether connecting `(from, from_port) → to` preserves all DAG invariants.
pub(crate) fn can_connect(
    flow: &Flow,
    from: &NodeId,
    from_port: &str,
    to: &NodeId,
) -> Result<(), ConnectReject> {
    if flow.node(from).is_none() {
        return Err(ConnectReject::MissingNode);
    }
    let Some(target) = flow.node(to) else {
        return Err(ConnectReject::MissingNode);
    };
    if from == to {
        return Err(ConnectReject::SelfLoop);
    }
    if matches!(target.kind, NodeKind::Trigger(_)) {
        return Err(ConnectReject::TargetIsTrigger);
    }
    if flow
        .edges
        .iter()
        .any(|e| &e.from == from && e.from_port == from_port && &e.to == to)
    {
        return Err(ConnectReject::DuplicateEdge);
    }
    if would_create_cycle(flow, from, to) {
        return Err(ConnectReject::CycleDetected);
    }
    Ok(())
}

/// Connects `(from, from_port) → to` in `flow` if valid, returning the new [`EdgeId`].
pub(crate) fn connect_nodes(
    flow: &mut Flow,
    from: &NodeId,
    from_port: &str,
    to: &NodeId,
) -> Result<EdgeId, ConnectReject> {
    can_connect(flow, from, from_port, to)?;
    let id = unique_edge_id(flow, "e");
    flow.edges.push(Edge {
        id: id.clone(),
        from: from.clone(),
        from_port: from_port.to_string(),
        to: to.clone(),
        to_port: "in".to_string(),
        label: None,
    });
    Ok(id)
}

/// Removes a single edge by ID. Returns `true` if the edge existed.
pub(crate) fn disconnect_edge(flow: &mut Flow, edge_id: &EdgeId) -> bool {
    let before = flow.edges.len();
    flow.edges.retain(|e| &e.id != edge_id);
    flow.edges.len() != before
}

/// Inserts `new_node` cleanly into the middle of `edge_id`, gently shifting downstream nodes right
/// when horizontal space is tight and expanding enclosing zones. Rejects trigger nodes.
pub(crate) fn insert_node_on_edge(
    flow: &mut Flow,
    edge_id: &EdgeId,
    mut new_node: Node,
) -> Option<NodeId> {
    if matches!(new_node.kind, NodeKind::Trigger(_)) {
        return None;
    }
    let edge_idx = flow.edges.iter().position(|e| &e.id == edge_id)?;
    let old_edge = flow.edges[edge_idx].clone();
    let from_pos = flow.node(&old_edge.from)?.position;
    let to_pos = flow.node(&old_edge.to)?.position;

    let min_gap = NODE_WIDTH + 56.0;
    let left_to_right = to_pos.x >= from_pos.x;
    let new_x = if left_to_right {
        ((from_pos.x + to_pos.x) * 0.5)
            .max(from_pos.x + min_gap)
            .round()
    } else {
        ((from_pos.x + to_pos.x) * 0.5).round()
    };
    let new_y = ((from_pos.y + to_pos.y) * 0.5).round();

    // Only shift nodes reachable downstream from `old_edge.to` (never unrelated branches or `from`).
    let needed_to_x = new_x + min_gap;
    if left_to_right && to_pos.x < needed_to_x {
        let shift = (needed_to_x - to_pos.x).round();
        let mut downstream = HashSet::new();
        let mut queue = VecDeque::new();
        downstream.insert(old_edge.to.clone());
        queue.push_back(old_edge.to.clone());
        while let Some(cur) = queue.pop_front() {
            for edge in &flow.edges {
                if edge.from == cur
                    && edge.to != old_edge.from
                    && downstream.insert(edge.to.clone())
                {
                    queue.push_back(edge.to.clone());
                }
            }
        }
        let cutoff = to_pos.x - 16.0;
        for node in &mut flow.nodes {
            if downstream.contains(&node.id) {
                node.position.x += shift;
            }
        }
        for zone in &mut flow.zones {
            if zone.x >= cutoff {
                zone.x += shift;
            } else if zone.x + zone.width >= cutoff {
                zone.width += shift;
            }
        }
    }

    if flow.node(&new_node.id).is_some() || new_node.id.as_str().trim().is_empty() {
        let stem = if new_node.id.as_str().trim().is_empty() {
            "node".to_string()
        } else {
            new_node.id.0.clone()
        };
        new_node.id = unique_node_id(flow, &stem);
    }
    new_node.position.x = new_x;
    new_node.position.y = new_y;
    let inserted_id = new_node.id.clone();
    let out_port = primary_output_port(&new_node);

    flow.nodes.push(new_node);
    flow.edges.remove(edge_idx);

    let edge_a = unique_edge_id(flow, "e");
    flow.edges.push(Edge {
        id: edge_a,
        from: old_edge.from,
        from_port: old_edge.from_port,
        to: inserted_id.clone(),
        to_port: "in".to_string(),
        label: old_edge.label,
    });
    let edge_b = unique_edge_id(flow, "e");
    flow.edges.push(Edge {
        id: edge_b,
        from: inserted_id.clone(),
        from_port: out_port,
        to: old_edge.to,
        to_port: old_edge.to_port,
        label: None,
    });
    Some(inserted_id)
}

/// Removes a node and every edge attached to it. Returns `true` if the node existed.
pub(crate) fn delete_node(flow: &mut Flow, node_id: &NodeId) -> bool {
    let before = flow.nodes.len();
    flow.nodes.retain(|n| &n.id != node_id);
    if flow.nodes.len() == before {
        return false;
    }
    flow.edges
        .retain(|e| &e.from != node_id && &e.to != node_id);
    true
}

/// Duplicates `node_id` with a fresh unique ID offset by `(+40, +50)` world pixels.
pub(crate) fn duplicate_node(flow: &mut Flow, node_id: &NodeId) -> Option<NodeId> {
    let mut copy = flow.node(node_id)?.clone();
    let new_id = unique_node_id(flow, copy.id.as_str());
    copy.id = new_id.clone();
    copy.position.x = (copy.position.x + 40.0).round();
    copy.position.y = (copy.position.y + 50.0).round();
    flow.nodes.push(copy);
    Some(new_id)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::flows::model::geometry::auto_layout_flow;
    use flux_flow::model::FLOW_SCHEMA_VERSION;
    use flux_flow::{
        Edge, EdgeId, Flow, FlowId, FlowScope, FluxOpConfig, LayoutPoint, Node, NodeId, NodeKind,
    };
    use std::collections::{BTreeMap, HashMap};

    fn test_flow(nodes: Vec<Node>, edges: Vec<Edge>) -> Flow {
        Flow {
            private: false,
            private_targets: Vec::new(),
            schema_version: FLOW_SCHEMA_VERSION,
            id: FlowId::from("edit-test"),
            name: "Edit Test".into(),
            description: String::new(),
            enabled: false,
            full_autonomy_confirmed: false,
            full_autonomy_hash: None,
            scope: FlowScope::Global,
            nodes,
            edges,
            zones: Vec::new(),
            metadata: HashMap::new(),
            extra: BTreeMap::new(),
        }
    }

    fn op_node(id: &str, x: f32, y: f32) -> Node {
        Node {
            id: NodeId::from(id),
            title: id.to_string(),
            description: String::new(),
            position: LayoutPoint { x, y },
            kind: NodeKind::FluxOp(FluxOpConfig::RouteProjectGroup),
        }
    }

    #[test]
    fn wire_connection_rejects_cycles_triggers_self_loops_and_duplicates() {
        let trig = Node {
            id: NodeId::from("t1"),
            title: "Trigger".into(),
            description: String::new(),
            position: LayoutPoint { x: 40.0, y: 100.0 },
            kind: NodeKind::Trigger(flux_flow::TriggerConfig {
                plugin_id: "flux.fluxgram".into(),
                trigger_id: "mention".into(),
                settings: serde_json::Value::Null,
                filter_self: true,
                stale_after_secs: 1800,
                coalesce_key_path: None,
                pause_policy: flux_flow::PausePolicy::QueueAndRun,
                output_port: "out".into(),
            }),
        };
        let mut flow = test_flow(
            vec![trig, op_node("a", 340.0, 100.0), op_node("b", 640.0, 100.0)],
            vec![],
        );

        assert_eq!(
            connect_nodes(&mut flow, &NodeId::from("a"), "ok", &NodeId::from("a")),
            Err(ConnectReject::SelfLoop)
        );
        assert_eq!(
            connect_nodes(&mut flow, &NodeId::from("a"), "ok", &NodeId::from("t1")),
            Err(ConnectReject::TargetIsTrigger)
        );

        let e1 = connect_nodes(&mut flow, &NodeId::from("t1"), "out", &NodeId::from("a")).unwrap();
        assert_eq!(
            connect_nodes(&mut flow, &NodeId::from("t1"), "out", &NodeId::from("a")),
            Err(ConnectReject::DuplicateEdge)
        );
        connect_nodes(&mut flow, &NodeId::from("a"), "ok", &NodeId::from("b")).unwrap();
        assert_eq!(
            connect_nodes(&mut flow, &NodeId::from("b"), "ok", &NodeId::from("a")),
            Err(ConnectReject::CycleDetected)
        );
        assert!(flow.validate().is_ok());

        assert!(disconnect_edge(&mut flow, &e1));
        assert!(!disconnect_edge(&mut flow, &e1));
    }

    #[test]
    fn insert_node_on_edge_splits_wire_and_shifts_downstream() {
        let mut flow = test_flow(
            vec![op_node("a", 40.0, 100.0), op_node("b", 340.0, 100.0)],
            vec![Edge {
                id: EdgeId::from("e1"),
                from: NodeId::from("a"),
                from_port: "ok".into(),
                to: NodeId::from("b"),
                to_port: "in".into(),
                label: Some("next".into()),
            }],
        );
        let inserted =
            insert_node_on_edge(&mut flow, &EdgeId::from("e1"), op_node("mid", 0.0, 0.0))
                .expect("insert should succeed");
        assert_eq!(inserted, NodeId::from("mid"));
        assert_eq!(flow.nodes.len(), 3);
        assert_eq!(flow.edges.len(), 2);
        assert!(flow.validate().is_ok());

        let mid = flow.node(&NodeId::from("mid")).unwrap();
        let b = flow.node(&NodeId::from("b")).unwrap();
        assert!(mid.position.x >= 40.0 + NODE_WIDTH + 56.0 - 1.0);
        assert!(b.position.x >= mid.position.x + NODE_WIDTH + 56.0 - 1.0);
        assert!(flow.edges.iter().any(|e| {
            e.from == NodeId::from("a") && e.to == inserted && e.label.as_deref() == Some("next")
        }));
        assert!(
            flow.edges
                .iter()
                .any(|e| e.from == inserted && e.to == NodeId::from("b"))
        );

        // Unrelated sibling branch must NOT shift when inserting on another wire.
        let mut branched = test_flow(
            vec![
                op_node("a", 40.0, 100.0),
                op_node("b", 340.0, 100.0),
                op_node("sib", 340.0, 320.0),
            ],
            vec![Edge {
                id: EdgeId::from("e1"),
                from: NodeId::from("a"),
                from_port: "ok".into(),
                to: NodeId::from("b"),
                to_port: "in".into(),
                label: None,
            }],
        );
        insert_node_on_edge(&mut branched, &EdgeId::from("e1"), op_node("mid", 0.0, 0.0)).unwrap();
        assert_eq!(
            branched.node(&NodeId::from("sib")).unwrap().position.x,
            340.0
        );
        assert!(branched.node(&NodeId::from("b")).unwrap().position.x > 340.0);
    }

    #[test]
    fn delete_and_duplicate_node_keep_graph_valid() {
        let mut flow = test_flow(
            vec![op_node("a", 40.0, 100.0), op_node("b", 340.0, 100.0)],
            vec![Edge {
                id: EdgeId::from("e1"),
                from: NodeId::from("a"),
                from_port: "ok".into(),
                to: NodeId::from("b"),
                to_port: "in".into(),
                label: None,
            }],
        );
        let dup = duplicate_node(&mut flow, &NodeId::from("a")).unwrap();
        assert_eq!(dup, NodeId::from("a-2"));
        assert_eq!(flow.node(&dup).unwrap().position.x, 80.0);
        assert_eq!(flow.node(&dup).unwrap().position.y, 150.0);

        assert!(delete_node(&mut flow, &NodeId::from("a")));
        assert!(flow.edges.is_empty());
        assert!(flow.validate().is_ok());
    }

    #[test]
    fn auto_layout_orders_columns_monotonically_without_overlap() {
        let mut flow = test_flow(
            vec![
                op_node("a", 800.0, 400.0),
                op_node("b", 100.0, 300.0),
                op_node("c", 120.0, 50.0),
                op_node("d", 10.0, 10.0),
            ],
            vec![
                Edge {
                    id: EdgeId::from("e1"),
                    from: NodeId::from("a"),
                    from_port: "ok".into(),
                    to: NodeId::from("b"),
                    to_port: "in".into(),
                    label: None,
                },
                Edge {
                    id: EdgeId::from("e2"),
                    from: NodeId::from("a"),
                    from_port: "ok".into(),
                    to: NodeId::from("c"),
                    to_port: "in".into(),
                    label: None,
                },
                Edge {
                    id: EdgeId::from("e3"),
                    from: NodeId::from("b"),
                    from_port: "ok".into(),
                    to: NodeId::from("d"),
                    to_port: "in".into(),
                    label: None,
                },
            ],
        );
        auto_layout_flow(&mut flow, &HashMap::new(), 2);
        let a = flow.node(&NodeId::from("a")).unwrap().position;
        let b = flow.node(&NodeId::from("b")).unwrap().position;
        let c = flow.node(&NodeId::from("c")).unwrap().position;
        let d = flow.node(&NodeId::from("d")).unwrap().position;
        assert!(a.x < b.x);
        assert!((b.x - c.x).abs() < 1.0);
        assert!(b.x < d.x);
        assert!((b.y - c.y).abs() >= 120.0);
    }
}
