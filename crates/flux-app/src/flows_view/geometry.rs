//! Pure geometric primitives for the Automations visual node canvas (ADR-045, Part 3a).
//!
//! Keeps pan/zoom transforms, viewport fitting, port anchor coordinates, cubic Bezier wire
//! evaluation, and two-stage wire hit-testing (AABB reject → curve distance) independent of GPUI
//! rendering so every edge case and the 50-node performance budget are unit-tested directly.

use std::collections::HashMap;

use flux_flow::{Flow, Node, NodeId, NodeKind};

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

pub(crate) const ZOOM_MIN: f32 = 0.35;
pub(crate) const ZOOM_MAX: f32 = 1.75;
pub(crate) const ZOOM_STEP: f32 = 1.12;
pub(crate) const FIT_MAX_ZOOM: f32 = 0.98;
pub(crate) const FIT_MIN_ZOOM: f32 = 0.40;

/// 2D point in either world space or canvas-local screen space.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Pt {
    pub x: f32,
    pub y: f32,
}

impl Pt {
    pub const fn new(x: f32, y: f32) -> Self {
        Self { x, y }
    }
}

/// Axis-aligned bounding box in world or screen space.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Rect {
    pub min_x: f32,
    pub min_y: f32,
    pub max_x: f32,
    pub max_y: f32,
}

impl Rect {
    pub fn from_xywh(x: f32, y: f32, w: f32, h: f32) -> Self {
        Self {
            min_x: x,
            min_y: y,
            max_x: x + w.max(0.0),
            max_y: y + h.max(0.0),
        }
    }

    pub fn width(self) -> f32 {
        (self.max_x - self.min_x).max(0.0)
    }

    pub fn height(self) -> f32 {
        (self.max_y - self.min_y).max(0.0)
    }

    pub fn padded(self, margin: f32) -> Self {
        Self {
            min_x: self.min_x - margin,
            min_y: self.min_y - margin,
            max_x: self.max_x + margin,
            max_y: self.max_y + margin,
        }
    }

    pub fn contains(self, pt: Pt) -> bool {
        pt.x >= self.min_x && pt.x <= self.max_x && pt.y >= self.min_y && pt.y <= self.max_y
    }

    pub fn intersects(self, other: Self) -> bool {
        self.min_x <= other.max_x
            && self.max_x >= other.min_x
            && self.min_y <= other.max_y
            && self.max_y >= other.min_y
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            min_x: self.min_x.min(other.min_x),
            min_y: self.min_y.min(other.min_y),
            max_x: self.max_x.max(other.max_x),
            max_y: self.max_y.max(other.max_y),
        }
    }
}

/// Visible padding insets inside the canvas viewport occupied by open overlay panels.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct ViewportInsets {
    pub left: f32,
    pub right: f32,
    pub top: f32,
    pub bottom: f32,
}

/// Camera transform for the infinite workflow canvas.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct CanvasCamera {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}

impl Default for CanvasCamera {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        }
    }
}

impl CanvasCamera {
    pub fn world_to_screen(self, pt: Pt) -> Pt {
        Pt::new(self.pan_x + pt.x * self.zoom, self.pan_y + pt.y * self.zoom)
    }

    #[cfg(test)]
    pub fn screen_to_world(self, pt: Pt) -> Pt {
        let z = self.zoom.max(0.01);
        Pt::new((pt.x - self.pan_x) / z, (pt.y - self.pan_y) / z)
    }

    pub fn world_rect_to_screen(self, rect: Rect) -> Rect {
        let tl = self.world_to_screen(Pt::new(rect.min_x, rect.min_y));
        let br = self.world_to_screen(Pt::new(rect.max_x, rect.max_y));
        Rect {
            min_x: tl.x,
            min_y: tl.y,
            max_x: br.x,
            max_y: br.y,
        }
    }

    /// Zooms to `next_zoom` (clamped) while keeping the world point under `anchor_screen` fixed.
    pub fn zoom_around(&mut self, anchor_screen: Pt, next_zoom: f32) {
        let clamped = next_zoom.clamp(ZOOM_MIN, ZOOM_MAX);
        if (clamped - self.zoom).abs() < 1e-4 {
            return;
        }
        let ratio = clamped / self.zoom.max(0.01);
        self.pan_x = anchor_screen.x - (anchor_screen.x - self.pan_x) * ratio;
        self.pan_y = anchor_screen.y - (anchor_screen.y - self.pan_y) * ratio;
        self.zoom = clamped;
    }

    /// Centers and scales `content` inside `(viewport_w, viewport_h)` respecting open panels.
    pub fn fit_bounds(
        &mut self,
        content: Option<Rect>,
        viewport_w: f32,
        viewport_h: f32,
        insets: ViewportInsets,
    ) {
        let Some(bounds) = content else {
            *self = Self::default();
            return;
        };
        if viewport_w <= 1.0 || viewport_h <= 1.0 {
            return;
        }
        let avail_w = (viewport_w - insets.left - insets.right).max(160.0);
        let avail_h = (viewport_h - insets.top - insets.bottom).max(120.0);
        let content_w = bounds.width().max(1.0);
        let content_h = bounds.height().max(1.0);
        let scale = (avail_w / content_w)
            .min(avail_h / content_h)
            .clamp(FIT_MIN_ZOOM, FIT_MAX_ZOOM);
        self.zoom = scale;
        self.pan_x = insets.left + (avail_w - content_w * scale) * 0.5 - bounds.min_x * scale;
        self.pan_y = insets.top + (avail_h - content_h * scale) * 0.5 - bounds.min_y * scale;
    }
}

/// Output port specification computed for a [`Node`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct OutputPortSpec {
    pub id: String,
    pub tone: PortTone,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PortTone {
    TriggerTelegram,
    TriggerTracker,
    Success,
    Accent,
    Info,
    Error,
    Muted,
}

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
        NodeKind::FluxOp(_) => {
            push_unique("ok", PortTone::Success);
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
            let chips = 28.0;
            let live = if has_extra_banner { 34.0 } else { 0.0 };
            chips + live
        }
        NodeKind::Trigger(_) | NodeKind::Guard(_) | NodeKind::Approval(_) => 26.0,
        NodeKind::PluginAction(_) | NodeKind::FluxOp(_) => 24.0,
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

/// Horizontal S-curve cubic Bezier wire between an output port (`p0`) and input port (`p3`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct WireCubic {
    pub p0: Pt,
    pub c1: Pt,
    pub c2: Pt,
    pub p3: Pt,
}

impl WireCubic {
    /// Builds a smooth horizontal S-curve matching `zen-studio.js`.
    pub fn between(p0: Pt, p3: Pt, min_handle: f32) -> Self {
        let dx = ((p3.x - p0.x).abs() * 0.48).max(min_handle);
        Self {
            p0,
            c1: Pt::new(p0.x + dx, p0.y),
            c2: Pt::new(p3.x - dx, p3.y),
            p3,
        }
    }

    /// Evaluates the cubic Bezier at parameter `t ∈ [0, 1]`.
    pub fn point_at(self, t: f32) -> Pt {
        let u = 1.0 - t;
        let uu = u * u;
        let tt = t * t;
        let uuu = uu * u;
        let ttt = tt * t;
        Pt::new(
            uuu * self.p0.x + 3.0 * uu * t * self.c1.x + 3.0 * u * tt * self.c2.x + ttt * self.p3.x,
            uuu * self.p0.y + 3.0 * uu * t * self.c1.y + 3.0 * u * tt * self.c2.y + ttt * self.p3.y,
        )
    }

    /// Midpoint `B(0.5)` for wire labels and mid-wire actions.
    pub fn midpoint(self) -> Pt {
        self.point_at(0.5)
    }

    /// Conservative bounding box covering all control points (convex hull property of Beziers).
    pub fn control_bbox(self) -> Rect {
        Rect {
            min_x: self.p0.x.min(self.c1.x).min(self.c2.x).min(self.p3.x),
            min_y: self.p0.y.min(self.c1.y).min(self.c2.y).min(self.p3.y),
            max_x: self.p0.x.max(self.c1.x).max(self.c2.x).max(self.p3.x),
            max_y: self.p0.y.max(self.c1.y).max(self.c2.y).max(self.p3.y),
        }
    }

    /// CSS/GPUI linear gradient angle in degrees pointing from `p0` to `p3`.
    ///
    /// Matches GPUI's `shaders.metal` formula `radians = (angle - 90°) * π / 180°`, where `90°`
    /// points strictly left-to-right `(+1, 0)`.
    pub fn gradient_angle_deg(self) -> f32 {
        let dx = self.p3.x - self.p0.x;
        let dy = self.p3.y - self.p0.y;
        if dx.abs() < 1e-3 && dy.abs() < 1e-3 {
            return 90.0;
        }
        (dy.atan2(dx).to_degrees() + 90.0).rem_euclid(360.0)
    }

    /// Two-stage hit-test required by the canvas optimization budget:
    /// 1. Fast AABB rejection against the padded convex-hull bounding box.
    /// 2. Piecewise-linear distance check along 12 curve segments.
    pub fn hit_test(self, pt: Pt, threshold: f32) -> Option<f32> {
        if !self.control_bbox().padded(threshold).contains(pt) {
            return None;
        }
        let dist_sq = self.distance_sq_to_point(pt);
        if dist_sq <= threshold * threshold {
            Some(dist_sq.sqrt())
        } else {
            None
        }
    }

    /// Minimum squared Euclidean distance from `pt` to a 12-segment polyline of this Bezier.
    pub fn distance_sq_to_point(self, pt: Pt) -> f32 {
        const SAMPLES: usize = 12;
        let mut prev = self.p0;
        let mut best = f32::INFINITY;
        for i in 1..=SAMPLES {
            let t = i as f32 / SAMPLES as f32;
            let curr = self.point_at(t);
            best = best.min(point_segment_dist_sq(pt, prev, curr));
            prev = curr;
        }
        best
    }
}

fn point_segment_dist_sq(p: Pt, a: Pt, b: Pt) -> f32 {
    let abx = b.x - a.x;
    let aby = b.y - a.y;
    let apx = p.x - a.x;
    let apy = p.y - a.y;
    let len_sq = abx * abx + aby * aby;
    let t = if len_sq <= 1e-6 {
        0.0
    } else {
        ((apx * abx + apy * aby) / len_sq).clamp(0.0, 1.0)
    };
    let cx = a.x + abx * t - p.x;
    let cy = a.y + aby * t - p.y;
    cx * cx + cy * cy
}

#[cfg(test)]
mod tests {
    use std::collections::{BTreeMap, HashMap};
    use std::time::Instant;

    use flux_flow::model::FLOW_SCHEMA_VERSION;
    use flux_flow::{
        Edge, EdgeId, Flow, FlowId, FlowScope, FluxOpConfig, LayoutPoint, Node, NodeId, NodeKind,
    };

    use super::*;

    #[test]
    fn camera_world_screen_round_trip_and_cursor_invariant_zoom() {
        let mut cam = CanvasCamera {
            pan_x: 120.0,
            pan_y: -45.0,
            zoom: 0.85,
        };
        let world = Pt::new(340.0, 210.0);
        let screen = cam.world_to_screen(world);
        let back = cam.screen_to_world(screen);
        assert!((back.x - world.x).abs() < 1e-3);
        assert!((back.y - world.y).abs() < 1e-3);

        // Zooming around an arbitrary screen anchor must leave that anchor's world point fixed.
        let anchor = Pt::new(512.0, 300.0);
        let before = cam.screen_to_world(anchor);
        cam.zoom_around(anchor, 1.35);
        let after = cam.screen_to_world(anchor);
        assert!((after.x - before.x).abs() < 1e-3);
        assert!((after.y - before.y).abs() < 1e-3);
    }

    #[test]
    fn fit_bounds_centers_graph_within_overlay_insets() {
        let mut cam = CanvasCamera::default();
        let content = Rect::from_xywh(40.0, 60.0, 1200.0, 320.0);
        let insets = ViewportInsets {
            left: 300.0,
            right: 40.0,
            top: 64.0,
            bottom: 240.0,
        };
        cam.fit_bounds(Some(content), 1400.0, 820.0, insets);

        let screen = cam.world_rect_to_screen(content);
        assert!(screen.min_x >= insets.left - 1.0);
        assert!(screen.max_x <= 1400.0 - insets.right + 1.0);
        assert!(screen.min_y >= insets.top - 1.0);
        assert!(screen.max_y <= 820.0 - insets.bottom + 1.0);
    }

    #[test]
    fn wire_cubic_hit_test_and_gradient_angle() {
        let wire = WireCubic::between(Pt::new(100.0, 200.0), Pt::new(400.0, 200.0), 60.0);
        // Horizontal left-to-right wire maps to CSS 90 degrees.
        assert!((wire.gradient_angle_deg() - 90.0).abs() < 0.01);

        // Point directly on midpoint hits with distance ~0.
        let mid = wire.midpoint();
        let hit = wire.hit_test(mid, 10.0).expect("midpoint must hit");
        assert!(hit < 0.5);

        // Point far outside AABB rejects immediately.
        assert!(wire.hit_test(Pt::new(100.0, 500.0), 10.0).is_none());

        // Point inside AABB of an S-curve but far from the curve itself must miss in stage 2.
        let sloped = WireCubic::between(Pt::new(0.0, 0.0), Pt::new(300.0, 200.0), 60.0);
        assert!(sloped.control_bbox().contains(Pt::new(10.0, 190.0)));
        assert!(sloped.hit_test(Pt::new(10.0, 190.0), 8.0).is_none());
    }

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
            let p0 = cam.world_to_screen(output_port_world(from, h, &ports, &edge.from_port));
            let p3 = cam.world_to_screen(input_port_world(to));
            let cubic = WireCubic::between(p0, p3, 60.0 * cam.zoom);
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
