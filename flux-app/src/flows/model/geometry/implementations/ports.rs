use std::collections::HashMap;

use flux_flow::{Flow, Node, NodeId, NodeKind};

use crate::flows::model::geometry::{OutputPortSpec, PortTone, Pt, Rect};

/// Logical world width of every node card at 100 % zoom (matches `zen-studio.css`).
pub(crate) const NODE_WIDTH: f32 = 256.0;

/// Logical world Y offset of a node's left input port center from the node top.
pub(crate) const PORT_IN_Y: f32 = 46.0;

/// Height of one output port row in logical world pixels.
pub(crate) const PORT_ROW_H: f32 = 20.0;

/// Vertical gap between output port rows in logical world pixels.
pub(crate) const PORT_ROW_GAP: f32 = 4.0;

/// Bottom padding below the last output port row in logical world pixels.
pub(crate) const PORT_BOTTOM_PAD: f32 = 7.0;

/// Top padding above the first output port row in logical world pixels.
pub(crate) const PORT_TOP_PAD: f32 = 6.0;

/// Radius of an input/output port dot in logical world pixels.
pub(crate) const PORT_RADIUS: f32 = 6.0;

/// Derives the ordered output ports shown at the bottom of a node card.
///
/// Always includes every port referenced by outgoing edges in `flow` so custom/future flows never
/// lose a wire anchor.
pub(crate) fn node_output_ports(flow: &Flow, node: &Node) -> Vec<OutputPortSpec> {
    let mut ports = Vec::new();
    let mut push_unique = |id: &str, tone: PortTone| {
        if !ports.iter().any(|p: &OutputPortSpec| p.id == id) {
            ports.push(OutputPortSpec {
                id: id.to_string(),
                tone,
            });
        }
    };

    match &node.kind {
        NodeKind::Trigger(cfg) => {
            let tone = if cfg.plugin_id == "flux.yandex" {
                PortTone::TriggerTracker
            } else if cfg.plugin_id == flux_flow::TIMER_PLUGIN_ID {
                PortTone::Info
            } else {
                PortTone::TriggerTelegram
            };
            push_unique(&cfg.output_port, tone);
        }
        NodeKind::Guard(_) => {
            push_unique("pass", PortTone::Success);
            push_unique("skip", PortTone::Muted);
        }
        NodeKind::QuotaRouter(cfg) => {
            if cfg.routes.is_empty() {
                push_unique(&cfg.ok_port, PortTone::Success);
            } else {
                for route in &cfg.routes {
                    let tone = match route.work_kind {
                        flux_flow::WorkKind::Code => PortTone::Success,
                        flux_flow::WorkKind::Chat => PortTone::Info,
                    };
                    push_unique(&route.output_port, tone);
                }
            }
            push_unique("pause", PortTone::Error);
        }
        NodeKind::Agent(cfg) => {
            if cfg.branches.is_empty() {
                push_unique(&cfg.default_port, PortTone::Accent);
            } else {
                for branch in &cfg.branches {
                    let tone = if branch.eq_ignore_ascii_case("ignore")
                        || branch.eq_ignore_ascii_case("skip")
                    {
                        PortTone::Muted
                    } else if branch.eq_ignore_ascii_case("fix")
                        || branch.eq_ignore_ascii_case("code")
                    {
                        PortTone::Success
                    } else {
                        PortTone::Info
                    };
                    push_unique(branch, tone);
                }
            }
        }
        NodeKind::Approval(_) => {
            push_unique("approved", PortTone::Success);
            push_unique("rejected", PortTone::Error);
        }
        NodeKind::PluginAction(cfg) => {
            // Terminal plugin actions without outgoing edges stay clean (no dangling port row).
            if flow.edges.iter().any(|e| e.from == node.id) {
                push_unique(&cfg.output_port, PortTone::Success);
            }
        }
        NodeKind::FluxOp(op) => {
            push_unique("ok", PortTone::Success);
            if matches!(op, flux_flow::FluxOpConfig::ProjectCheck { .. }) {
                push_unique("fail", PortTone::Error);
            }
        }
    }

    // Include any extra ports referenced by edges in the graph.
    for edge in &flow.edges {
        if edge.from == node.id && edge.from_port != "*" {
            push_unique(&edge.from_port, PortTone::Accent);
        }
    }
    ports
}

/// Estimates a node's logical world height before the first layout measurement pass.
pub(crate) fn estimate_node_height(
    node: &Node,
    output_count: usize,
    agent_count: usize,
    has_extra_banner: bool,
) -> f32 {
    let base_header_and_desc = 104.0;
    let body_extra = match &node.kind {
        NodeKind::QuotaRouter(_) => {
            let meter_rows = agent_count.max(1) as f32 * 22.0 + 18.0;
            let region = if has_extra_banner { 34.0 } else { 0.0 };
            meter_rows + region
        }
        NodeKind::Agent(_) => {
            let chips = 56.0;
            let live = if has_extra_banner { 34.0 } else { 0.0 };
            chips + live
        }
        NodeKind::Trigger(_) | NodeKind::Guard(_) | NodeKind::Approval(_) => 44.0,
        NodeKind::PluginAction(_) | NodeKind::FluxOp(_) => 40.0,
    };
    let ports_h = if output_count > 0 {
        PORT_TOP_PAD
            + PORT_BOTTOM_PAD
            + output_count as f32 * PORT_ROW_H
            + output_count.saturating_sub(1) as f32 * PORT_ROW_GAP
            + 1.0
    } else {
        0.0
    };
    base_header_and_desc + body_extra + ports_h
}

/// Returns the logical world height of `node`, preferring a real measured height when available.
pub(crate) fn resolved_node_height(
    node: &Node,
    measured: &HashMap<NodeId, f32>,
    output_count: usize,
    agent_count: usize,
    has_extra_banner: bool,
) -> f32 {
    measured
        .get(&node.id)
        .copied()
        .filter(|h| h.is_finite() && *h >= 60.0)
        .unwrap_or_else(|| estimate_node_height(node, output_count, agent_count, has_extra_banner))
}

/// Computes the world-space center of a node's left input port.
pub(crate) fn input_port_world(node: &Node) -> Pt {
    Pt::new(node.position.x, node.position.y + PORT_IN_Y)
}

/// Computes the world-space center of a node's output port `port_id` given the node's resolved
/// world height and ordered output port list.
pub(crate) fn output_port_world(
    node: &Node,
    node_height: f32,
    ports: &[OutputPortSpec],
    port_id: &str,
) -> Pt {
    let x = node.position.x + NODE_WIDTH;
    if ports.is_empty() {
        return Pt::new(x, node.position.y + node_height * 0.5);
    }
    let idx = ports.iter().position(|p| p.id == port_id).unwrap_or(0);
    let from_bottom = ports.len() - 1 - idx;
    let y = node.position.y + node_height
        - PORT_BOTTOM_PAD
        - from_bottom as f32 * (PORT_ROW_H + PORT_ROW_GAP)
        - PORT_ROW_H * 0.5;
    Pt::new(x, y)
}

/// Computes the combined world bounding box of all nodes and zones in `flow`.
pub(crate) fn flow_content_bounds(
    flow: &Flow,
    measured: &HashMap<NodeId, f32>,
    agent_count: usize,
) -> Option<Rect> {
    let mut acc: Option<Rect> = None;
    for node in &flow.nodes {
        let outs = node_output_ports(flow, node);
        let h = resolved_node_height(node, measured, outs.len(), agent_count, false);
        let r = Rect::from_xywh(node.position.x, node.position.y, NODE_WIDTH, h);
        acc = Some(match acc {
            Some(prev) => prev.union(r),
            None => r,
        });
    }
    for zone in &flow.zones {
        let r = Rect::from_xywh(zone.x, zone.y, zone.width, zone.height);
        acc = Some(match acc {
            Some(prev) => prev.union(r),
            None => r,
        });
    }
    acc
}
