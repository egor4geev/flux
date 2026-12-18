//! Pure geometric primitives for the Automations visual node canvas (ADR-045, Part 3a).
//!
//! Keeps pan/zoom transforms, viewport fitting, port anchor coordinates, cubic Bezier wire
//! evaluation, and two-stage wire hit-testing (AABB reject → curve distance) independent of GPUI
//! rendering so every edge case and the 50-node performance budget are unit-tested directly.

use std::collections::{HashMap, HashSet, VecDeque};

use flux_flow::{Edge, EdgeId, Flow, Node, NodeId, NodeKind};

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

// --- Graph editing, validation, and auto-layout (Part 3b) ---

/// Reason a proposed wire connection was rejected.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum ConnectReject {
    MissingNode,
    SelfLoop,
    TargetIsTrigger,
    DuplicateEdge,
    CycleDetected,
}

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
