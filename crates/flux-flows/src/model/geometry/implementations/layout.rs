use std::collections::{HashMap, VecDeque};

use flux_flow::{Flow, NodeId};

use crate::model::geometry::{NODE_WIDTH, Pt, Rect, estimate_node_height, node_output_ports};

/// Deterministic left-to-right layered DAG layout ("Auto-layout" / «Выровнять»).
///
/// Assigns topological columns via longest path from roots, orders each column by upstream
/// barycenter Y (ties broken by original Y for visual stability), centers columns vertically,
/// and refits existing semantic zones around their member nodes.
pub(crate) fn auto_layout_flow(
    flow: &mut Flow,
    measured: &HashMap<NodeId, f32>,
    agent_count: usize,
) {
    if flow.nodes.is_empty() {
        return;
    }

    // Snapshot node heights and original positions + zone membership before rearranging.
    let mut heights: HashMap<NodeId, f32> = HashMap::with_capacity(flow.nodes.len());
    let mut orig_pos: HashMap<NodeId, Pt> = HashMap::with_capacity(flow.nodes.len());
    for node in &flow.nodes {
        let ports = node_output_ports(flow, node);
        let est = estimate_node_height(node, ports.len(), agent_count, false);
        // Honor real rendered heights (so zoomed-out text wrapping doesn't collide) while clamping
        // below by `est` (so zoomed-in font clamping never packs cards too tightly for 100% zoom)
        // and above by `1.9 * est` (so extreme 25% zoom never creates huge vertical gaps).
        let h = measured
            .get(&node.id)
            .copied()
            .filter(|m| m.is_finite() && *m >= 60.0)
            .map_or(est, |m| m.max(est).min(est * 1.9));
        heights.insert(node.id.clone(), h);
        orig_pos.insert(node.id.clone(), Pt::new(node.position.x, node.position.y));
    }

    let zone_members: Vec<Vec<NodeId>> = flow
        .zones
        .iter()
        .map(|z| {
            let zr = Rect::from_xywh(z.x, z.y, z.width, z.height).padded(8.0);
            flow.nodes
                .iter()
                .filter(|n| {
                    let h = heights.get(&n.id).copied().unwrap_or(140.0);
                    let cx = n.position.x + NODE_WIDTH * 0.5;
                    let cy = n.position.y + h * 0.5;
                    zr.contains(Pt::new(cx, cy))
                })
                .map(|n| n.id.clone())
                .collect()
        })
        .collect();

    // Build adjacency and indegrees for topological longest-path layering.
    let mut indegree: HashMap<NodeId, usize> =
        flow.nodes.iter().map(|n| (n.id.clone(), 0)).collect();
    let mut outgoing: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    let mut incoming: HashMap<NodeId, Vec<NodeId>> = HashMap::new();
    for edge in &flow.edges {
        if indegree.contains_key(&edge.from) && indegree.contains_key(&edge.to) {
            outgoing
                .entry(edge.from.clone())
                .or_default()
                .push(edge.to.clone());
            incoming
                .entry(edge.to.clone())
                .or_default()
                .push(edge.from.clone());
            *indegree.entry(edge.to.clone()).or_default() += 1;
        }
    }

    let mut col_of: HashMap<NodeId, usize> = HashMap::with_capacity(flow.nodes.len());
    let mut queue: VecDeque<NodeId> = flow
        .nodes
        .iter()
        .filter(|n| indegree.get(&n.id).copied().unwrap_or(0) == 0)
        .map(|n| n.id.clone())
        .collect();
    for root in &queue {
        col_of.insert(root.clone(), 0);
    }

    while let Some(id) = queue.pop_front() {
        let cur_col = col_of.get(&id).copied().unwrap_or(0);
        if let Some(nexts) = outgoing.get(&id) {
            for next in nexts {
                let entry = col_of.entry(next.clone()).or_insert(0);
                if cur_col + 1 > *entry {
                    *entry = cur_col + 1;
                }
                if let Some(deg) = indegree.get_mut(next) {
                    *deg = deg.saturating_sub(1);
                    if *deg == 0 {
                        queue.push_back(next.clone());
                    }
                }
            }
        }
    }

    // Fallback for any disconnected or cyclic nodes left unvisited.
    for node in &flow.nodes {
        col_of.entry(node.id.clone()).or_insert(0);
    }

    let max_col = col_of.values().copied().max().unwrap_or(0);
    let mut columns: Vec<Vec<NodeId>> = vec![Vec::new(); max_col + 1];
    for node in &flow.nodes {
        let c = col_of.get(&node.id).copied().unwrap_or(0);
        columns[c].push(node.id.clone());
    }

    let col_step = NODE_WIDTH + 68.0;
    let row_gap = 44.0;
    let base_x = 40.0;
    let top_pad = if flow.zones.is_empty() { 40.0 } else { 82.0 };

    // Order each column and compute vertical spans.
    let mut placed_center_y: HashMap<NodeId, f32> = HashMap::with_capacity(flow.nodes.len());
    let mut col_heights: Vec<f32> = Vec::with_capacity(columns.len());

    for (col_idx, col_nodes) in columns.iter_mut().enumerate() {
        col_nodes.sort_by(|a, b| {
            let key = |id: &NodeId| -> (f32, f32) {
                let orig = orig_pos.get(id).copied().unwrap_or_default();
                let bary = if col_idx == 0 {
                    orig.y
                } else if let Some(preds) = incoming.get(id) {
                    let mut sum = 0.0;
                    let mut count = 0usize;
                    for p in preds {
                        if let Some(&py) = placed_center_y.get(p) {
                            sum += py;
                            count += 1;
                        }
                    }
                    if count > 0 {
                        sum / count as f32
                    } else {
                        orig.y
                    }
                } else {
                    orig.y
                };
                (bary, orig.y)
            };
            let ka = key(a);
            let kb = key(b);
            ka.0.total_cmp(&kb.0)
                .then_with(|| ka.1.total_cmp(&kb.1))
                .then_with(|| a.as_str().cmp(b.as_str()))
        });

        let total_h: f32 = col_nodes
            .iter()
            .enumerate()
            .map(|(i, id)| {
                let h = heights.get(id).copied().unwrap_or(140.0);
                h + if i > 0 { row_gap } else { 0.0 }
            })
            .sum();
        col_heights.push(total_h);

        let mut cursor_y = 0.0;
        for id in col_nodes.iter() {
            let h = heights.get(id).copied().unwrap_or(140.0);
            placed_center_y.insert(id.clone(), cursor_y + h * 0.5);
            cursor_y += h + row_gap;
        }
    }

    let max_col_h = col_heights.iter().copied().fold(0.0_f32, f32::max);
    let mut final_pos: HashMap<NodeId, Pt> = HashMap::with_capacity(flow.nodes.len());
    for (col_idx, col_nodes) in columns.iter().enumerate() {
        let x = (base_x + col_idx as f32 * col_step).round();
        let mut y = (top_pad + (max_col_h - col_heights[col_idx]) * 0.5).round();
        for id in col_nodes {
            let h = heights.get(id).copied().unwrap_or(140.0);
            final_pos.insert(id.clone(), Pt::new(x, y));
            y = (y + h + row_gap).round();
        }
    }

    for node in &mut flow.nodes {
        if let Some(pos) = final_pos.get(&node.id) {
            node.position.x = pos.x;
            node.position.y = pos.y;
        }
    }

    // Refit existing semantic zones cleanly around their member nodes.
    for (zone, members) in flow.zones.iter_mut().zip(zone_members.iter()) {
        if members.is_empty() {
            continue;
        }
        let mut bounds: Option<Rect> = None;
        for id in members {
            if let Some(pos) = final_pos.get(id) {
                let h = heights.get(id).copied().unwrap_or(140.0);
                let r = Rect::from_xywh(pos.x, pos.y, NODE_WIDTH, h);
                bounds = Some(match bounds {
                    Some(prev) => prev.union(r),
                    None => r,
                });
            }
        }
        if let Some(b) = bounds {
            zone.x = (b.min_x - 22.0).round();
            zone.y = (b.min_y - 44.0).round();
            zone.width = (b.width() + 44.0).round();
            zone.height = (b.height() + 68.0).round();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::geometry::{
        CanvasCamera, WireCubic, input_port_world, output_port_world, resolved_node_height,
    };
    use flux_flow::model::FLOW_SCHEMA_VERSION;
    use flux_flow::{
        Edge, EdgeId, Flow, FlowId, FlowScope, FluxOpConfig, LayoutPoint, Node, NodeId, NodeKind,
    };
    use std::collections::{BTreeMap, HashMap};
    use std::time::Instant;

    #[test]
    fn fifty_node_layout_culling_and_wire_hit_testing_stays_well_under_120hz_budget() {
        let mut nodes = Vec::with_capacity(50);
        let mut edges = Vec::with_capacity(80);
        for i in 0..50usize {
            let col = i % 10;
            let row = i / 10;
            nodes.push(Node {
                id: NodeId::new(format!("n{i}")),
                title: format!("Node {i}"),
                description: String::new(),
                position: LayoutPoint {
                    x: col as f32 * 320.0,
                    y: row as f32 * 220.0,
                },
                kind: NodeKind::FluxOp(FluxOpConfig::RouteProjectGroup),
            });
            if col + 1 < 10 {
                edges.push(Edge {
                    id: EdgeId::new(format!("e_h_{i}")),
                    from: NodeId::new(format!("n{i}")),
                    from_port: "ok".into(),
                    to: NodeId::new(format!("n{}", i + 1)),
                    to_port: "in".into(),
                    label: None,
                });
            }
            if row + 1 < 5 && col % 2 == 0 {
                edges.push(Edge {
                    id: EdgeId::new(format!("e_v_{i}")),
                    from: NodeId::new(format!("n{i}")),
                    from_port: "ok".into(),
                    to: NodeId::new(format!("n{}", i + 10)),
                    to_port: "in".into(),
                    label: None,
                });
            }
        }
        let flow = Flow {
            private: false,
            private_targets: Vec::new(),
            schema_version: FLOW_SCHEMA_VERSION,
            id: FlowId::from("perf-50"),
            name: "Perf 50".into(),
            description: String::new(),
            enabled: true,
            full_autonomy_confirmed: false,
            full_autonomy_hash: None,
            scope: FlowScope::Global,
            nodes,
            edges,
            zones: Vec::new(),
            metadata: HashMap::new(),
            extra: BTreeMap::new(),
        };
        let measured = HashMap::new();
        let cam = CanvasCamera {
            pan_x: -100.0,
            pan_y: -40.0,
            zoom: 0.85,
        };
        let viewport = Rect::from_xywh(0.0, 0.0, 1440.0, 900.0);
        let cursor = Pt::new(500.0, 300.0);

        let start = Instant::now();
        let mut visible_wires = 0usize;
        for edge in &flow.edges {
            let Some(from) = flow.node(&edge.from) else {
                continue;
            };
            let Some(to) = flow.node(&edge.to) else {
                continue;
            };
            let ports = node_output_ports(&flow, from);
            let h = resolved_node_height(from, &measured, ports.len(), 2, false);
            let at = |node: &Node| Pt::new(node.position.x, node.position.y);
            let p0 = cam.world_to_screen(output_port_world(at(from), h, &ports, &edge.from_port));
            let p3 = cam.world_to_screen(input_port_world(at(to)));
            let cubic = WireCubic::between(p0, p3, cam.zoom);
            if cubic.control_bbox().padded(12.0).intersects(viewport) {
                visible_wires += 1;
                let _ = cubic.hit_test(cursor, 10.0);
            }
        }
        let elapsed = start.elapsed();
        assert!(visible_wires > 0);
        // Must stay comfortably below the 8 ms (120 Hz) frame budget even in unoptimized debug builds.
        assert!(
            elapsed.as_millis() < 8,
            "50-node wire pass took {elapsed:?}, exceeding 8 ms 120 Hz budget"
        );
    }
}
