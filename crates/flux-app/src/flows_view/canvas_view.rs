//! Full-bleed interactive GPUI node canvas for Automations (ADR-045, Part 3a).
//!
//! Layers (bottom to top):
//! 1. Ambient dot-grid background, dashed semantic zones, and gradient cubic Bezier wires
//!    (`PathBuilder::cubic_bezier_to` + `window.paint_path(..., linear_gradient(...))`), plus a
//!    30 fps animated signal pulse strictly while a run is actively executing (0 idle frames).
//! 2. Semantic zone header labels and wire midpoint pills.
//! 3. Frustum-culled semantic node cards (Trigger, Guard, Limits & Country, Agent, Approval,
//!    Plugin Action, Flux Op) with synced input/output port dots, embedded 5h quota bars, live
//!    country pause banners, and Agent live activity strip with "Chat ↗".

use std::collections::HashMap;
use std::rc::Rc;

use flux_flow::{
    AgentSelection, AgentStepSession, ApprovalMode, EdgeId, Flow, FlowId, FlowScope, Node, NodeId,
    NodeKind, PausePolicy, SandboxProfile, Zone, ZoneTone,
};
use gpui::{
    AnyElement, App, Bounds, BoxShadow, Context, Corners, Div, FontWeight, Hsla, IntoElement,
    MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, PathBuilder, PinchEvent, Pixels,
    ScrollDelta, ScrollWheelEvent, SharedString, Window, canvas, div, fill, linear_color_stop,
    linear_gradient, point, prelude::*, px, size,
};

use super::geometry::{
    CanvasCamera, NODE_WIDTH, OutputPortSpec, PORT_BOTTOM_PAD, PORT_IN_Y, PORT_RADIUS,
    PORT_ROW_GAP, PORT_ROW_H, PORT_TOP_PAD, PortTone, Pt, Rect, WireCubic, can_connect,
    input_port_world, node_output_ports, output_port_world, resolved_node_height,
};
use super::groups::zone_title_size;
use super::{
    CanvasInteraction, FlowsView, NodeTraceBadge, ResolvedTrace, WireDraw, format_duration_ms,
    plugin_short_name, port_label_for_node, trigger_label,
};
use crate::claude::{self, LimitLevel};
use crate::flow_service::LiveNodeState;
use crate::flow_templates::TemplateKind;
use crate::i18n::{tr, trf};
use crate::icons::{self, IconName, icon};
use crate::motion;
use crate::region_guard::{self, Verdict};
use crate::settings::UiStyle;
use crate::theme::{self, UiColors};
use crate::ui::{self, RADIUS_MD, RADIUS_SM, RADIUS_XL};

/// Below this zoom a node card shows its compact face: the icon, the category and a large title
/// over the same footprint (the full card is still laid out, invisibly, so the card keeps its
/// height and its ports stay where the wires end).
const COMPACT_ZOOM: f32 = 0.5;
/// Screen sizes of the compact face, fixed so the titles stay readable however far it zooms out.
const COMPACT_PAD: f32 = 7.0;
const COMPACT_CATEGORY_PX: f32 = 7.5;
const COMPACT_TITLE_PX: f32 = 9.5;
const COMPACT_TITLE_LINE: f32 = 12.0;
const COMPACT_HEAD_H: f32 = 14.0;
const COMPACT_GAP: f32 = 3.0;
/// The header icon of the compact face is drawn as at this zoom (a 14 px tile).
const COMPACT_ICON_ZOOM: f32 = 0.5;

/// Mixes two [`Hsla`] colors in RGBA space and forces full opacity for opaque canvas surfaces.
pub(super) fn mix_opaque(a: Hsla, b: Hsla, t: f32) -> Hsla {
    let t = t.clamp(0.0, 1.0);
    let ra = a.to_rgb();
    let rb = b.to_rgb();
    let mut mixed = Hsla::from(gpui::Rgba {
        r: ra.r + (rb.r - ra.r) * t,
        g: ra.g + (rb.g - ra.g) * t,
        b: ra.b + (rb.b - ra.b) * t,
        a: 1.0,
    });
    mixed.a = 1.0;
    mixed
}

/// Canvas surface color derived strictly from `UiColors` tokens (deep on Night, soft cool on Day).
pub(super) fn canvas_bg(ui: UiColors) -> Hsla {
    mix_opaque(ui.island, ui.frame, 0.55)
}

/// Semantic accent color for each [`NodeKind`], derived solely from [`UiColors`].
pub(super) fn node_accent_color(kind: &NodeKind, ui: UiColors) -> Hsla {
    match kind {
        NodeKind::Trigger(cfg) => {
            if cfg.plugin_id == "flux.yandex" {
                ui.amber
            } else if cfg.plugin_id == "flux.fluxgram" {
                ui.cyan
            } else {
                ui.info
            }
        }
        NodeKind::Guard(_) => ui.amber,
        NodeKind::QuotaRouter(_) => ui.orange,
        NodeKind::Agent(_) => ui.accent,
        NodeKind::Approval(_) => ui.warning,
        NodeKind::PluginAction(_) => ui.success,
        NodeKind::FluxOp(_) => ui.violet,
    }
}

pub(super) fn node_icon_name(kind: &NodeKind) -> IconName {
    match kind {
        NodeKind::Trigger(cfg) => match cfg.plugin_id.as_str() {
            "flux.fluxgram" => IconName::Send,
            "flux.yandex" => {
                if cfg.trigger_id == "board-update" {
                    IconName::Board
                } else {
                    IconName::Bell
                }
            }
            "flux.timer" => IconName::Clock,
            _ => IconName::Bolt,
        },
        NodeKind::Guard(cfg) => {
            if cfg.quiet_hours.is_some() && cfg.cooldown_secs == 0 && cfg.max_streak == 0 {
                IconName::Moon
            } else {
                IconName::Filter
            }
        }
        NodeKind::QuotaRouter(_) => IconName::Gauge,
        NodeKind::Agent(cfg) => {
            if !cfg.branches.is_empty() && cfg.max_turns <= 1 {
                IconName::Bolt
            } else {
                IconName::Agents
            }
        }
        NodeKind::Approval(_) => IconName::Shield,
        NodeKind::PluginAction(cfg) => match (cfg.plugin_id.as_str(), cfg.tool_name.as_str()) {
            ("flux.fluxgram", _) => IconName::Chat,
            ("flux.yandex", "transition_task") => IconName::ArrowRight,
            ("flux.yandex", _) => IconName::Chat,
            ("flux.remote", _) => IconName::Phone,
            _ => IconName::Plug,
        },
        NodeKind::FluxOp(op) => match op {
            flux_flow::FluxOpConfig::ProjectCheck { .. } => IconName::Terminal,
            flux_flow::FluxOpConfig::GitWorktree { .. } => IconName::Branch,
            flux_flow::FluxOpConfig::Notify { also_remote, .. } => {
                if *also_remote {
                    IconName::Phone
                } else {
                    IconName::Bell
                }
            }
            flux_flow::FluxOpConfig::RouteProjectGroup => IconName::Folder,
        },
    }
}

pub(super) fn node_category_label(kind: &NodeKind) -> &'static str {
    match kind {
        NodeKind::Trigger(_) => tr("Trigger"),
        NodeKind::Guard(_) => tr("Guard"),
        NodeKind::QuotaRouter(_) => tr("Quotas"),
        NodeKind::Agent(_) => tr("Agent"),
        NodeKind::Approval(_) => tr("Control"),
        NodeKind::PluginAction(_) => tr("Action"),
        NodeKind::FluxOp(_) => "Flux",
    }
}

pub(super) fn node_source_label(kind: &NodeKind, cx: &App) -> String {
    match kind {
        NodeKind::Trigger(cfg) => plugin_short_name(&cfg.plugin_id, cx),
        NodeKind::PluginAction(cfg) => plugin_short_name(&cfg.plugin_id, cx),
        NodeKind::Agent(_) => tr("Agents").to_string(),
        NodeKind::Guard(_) | NodeKind::QuotaRouter(_) | NodeKind::Approval(_) => {
            tr("Flux Core").to_string()
        }
        NodeKind::FluxOp(_) => "Flux".to_string(),
    }
}

fn port_tone_color(tone: PortTone, ui: UiColors) -> Hsla {
    match tone {
        PortTone::TriggerTelegram => ui.cyan,
        PortTone::TriggerTracker => ui.amber,
        PortTone::Success => ui.success,
        PortTone::Accent => ui.accent,
        PortTone::Info => ui.info,
        PortTone::Error => ui.error,
        PortTone::Muted => ui.dim,
    }
}

pub(super) fn zone_tone_color(tone: ZoneTone, ui: UiColors) -> Hsla {
    match tone {
        ZoneTone::Input => ui.cyan,
        ZoneTone::Autonomous => ui.success,
        ZoneTone::Approval => ui.warning,
        ZoneTone::Neutral => ui.dim,
    }
}

/// Precomputed wire geometry used by both the paint canvas and wire label pills.
#[derive(Clone)]
struct PaintedWire {
    edge_id: EdgeId,
    cubic: WireCubic,
    from_color: Hsla,
    to_color: Hsla,
    label: Option<String>,
    traced: bool,
    hovered: bool,
}

/// Precomputed zone geometry for canvas painting (`rect` on screen, `world` in the flow).
#[derive(Clone)]
pub(super) struct PaintedZone {
    pub id: String,
    pub rect: Rect,
    pub world: Rect,
    pub color: Hsla,
    pub title: String,
    pub selected: bool,
    /// Screen x where the title strip starts: the frame's left edge, or further right when another
    /// group's title already sits there (a group made inside a template group shares its top edge).
    pub title_left: f32,
}

/// Live temporary Bezier wire painted while the user drags from an output port.
#[derive(Clone, Copy)]
struct TempPaintedWire {
    cubic: WireCubic,
    color: Hsla,
    snapped: bool,
    invalid: bool,
}

impl FlowsView {
    /// Returns a node's effective world position, overlaying live drag offsets without disk I/O.
    pub(super) fn effective_node_pos(&self, node: &Node) -> Pt {
        let stored = Pt::new(node.position.x, node.position.y);
        match &self.interaction {
            Some(CanvasInteraction::NodeDrag(drag)) => {
                if drag.node_id == node.id {
                    return drag.current_pos;
                }
                if let Some((_, orig)) = drag.companions.iter().find(|(id, _)| id == &node.id) {
                    return Pt::new(
                        orig.x + drag.current_pos.x - drag.orig_pos.x,
                        orig.y + drag.current_pos.y - drag.orig_pos.y,
                    );
                }
                stored
            }
            Some(CanvasInteraction::ZoneDrag(drag)) if drag.members.contains(&node.id) => {
                Pt::new(stored.x + drag.delta.x, stored.y + drag.delta.y)
            }
            _ => stored,
        }
    }

    /// A group's world frame, overlaying a live drag or resize of it.
    fn effective_zone_rect(&self, zone: &Zone) -> Rect {
        match &self.interaction {
            Some(CanvasInteraction::ZoneDrag(drag)) if drag.zone_id == zone.id => Rect::from_xywh(
                zone.x + drag.delta.x,
                zone.y + drag.delta.y,
                zone.width,
                zone.height,
            ),
            Some(CanvasInteraction::ZoneResize(resize)) if resize.zone_id == zone.id => {
                Rect::from_xywh(zone.x, zone.y, resize.size.0, resize.size.1)
            }
            _ => Rect::from_xywh(zone.x, zone.y, zone.width, zone.height),
        }
    }

    /// Renders the full-bleed interactive canvas layer (backdrop, zones, wires, nodes, empty card).
    pub(super) fn render_canvas_stage(
        &self,
        flow: Option<&Flow>,
        trace: Option<&ResolvedTrace>,
        metrics: super::OverlayMetrics,
        kill_switch: bool,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let style = ui::style(cx);
        let bg = canvas_bg(ui);
        let is_light = bg.l > 0.5;
        let camera = self.camera;
        let is_panning = matches!(self.interaction, Some(CanvasInteraction::Pan(_)));
        let is_dragging_wire = matches!(self.interaction, Some(CanvasInteraction::WireDraw(_)));
        let is_catalog_dragging = matches!(
            self.interaction,
            Some(CanvasInteraction::CatalogDrag(ref d)) if d.moved
        );
        let viewport_cell = self.viewport_bounds.clone();
        let measured = self.measured_heights.borrow();

        // Count enabled agents once for accurate quota height fallback.
        let enabled_agent_count = crate::agent_registry::enabled_factories(cx).len().max(1);

        let mut zones_paint = Vec::new();
        let mut wires_paint = Vec::new();
        let mut node_port_cache: HashMap<NodeId, (f32, Vec<OutputPortSpec>, Pt)> = HashMap::new();
        let mut visible_nodes: Vec<(&Node, f32, Vec<OutputPortSpec>)> = Vec::new();
        let mut visible_rects: Vec<(NodeId, Rect)> = Vec::new();
        let mut all_world_rects: Vec<(NodeId, Rect)> = Vec::new();

        let vp_bounds = viewport_cell.get();
        let vp_screen = Rect::from_xywh(
            0.0,
            0.0,
            f32::from(vp_bounds.size.width).max(1600.0),
            f32::from(vp_bounds.size.height).max(1000.0),
        );

        if let Some(flow) = flow {
            for node in &flow.nodes {
                let ports = node_output_ports(flow, node);
                let extra_banner = self.node_has_extra_banner(flow, node, trace, cx);
                let h = resolved_node_height(
                    node,
                    &measured,
                    ports.len(),
                    enabled_agent_count,
                    extra_banner,
                );
                let pos = self.effective_node_pos(node);
                let world_rect = Rect::from_xywh(pos.x, pos.y, NODE_WIDTH, h);
                all_world_rects.push((node.id.clone(), world_rect));
                let screen_rect = camera.world_rect_to_screen(world_rect);
                if screen_rect.padded(48.0).intersects(vp_screen) {
                    visible_nodes.push((node, h, ports.clone()));
                    visible_rects.push((node.id.clone(), screen_rect));
                }
                node_port_cache.insert(node.id.clone(), (h, ports, pos));
            }

            // Paint semantic zones, auto-expanding their bottom slightly if a live banner
            // (e.g. country pause or active chat strip) makes an enclosed node taller.
            for zone in &flow.zones {
                let zr = self.effective_zone_rect(zone);
                let mut max_bottom = zr.max_y;
                for node in &flow.nodes {
                    let (nh, _, pos) = node_port_cache
                        .get(&node.id)
                        .map(|(h, _, p)| (*h, (), *p))
                        .unwrap_or((140.0, (), Pt::new(node.position.x, node.position.y)));
                    let in_x = pos.x >= zr.min_x - 8.0 && pos.x + NODE_WIDTH <= zr.max_x + 8.0;
                    let in_y = pos.y >= zr.min_y - 8.0 && pos.y <= zr.max_y + 8.0;
                    if in_x && in_y {
                        max_bottom = max_bottom.max(pos.y + nh + 22.0);
                    }
                }
                let world = Rect::from_xywh(zr.min_x, zr.min_y, zr.width(), max_bottom - zr.min_y);
                let rect = camera.world_rect_to_screen(world);
                if rect.padded(24.0).intersects(vp_screen) {
                    zones_paint.push(PaintedZone {
                        id: zone.id.clone(),
                        rect,
                        world,
                        color: zone_tone_color(zone.tone, ui),
                        title: zone.title.clone(),
                        selected: self.selected_zone.as_ref() == Some(&zone.id),
                        title_left: rect.min_x,
                    });
                }
            }

            for edge in &flow.edges {
                let (Some(from_node), Some(to_node)) = (flow.node(&edge.from), flow.node(&edge.to))
                else {
                    continue;
                };
                let (from_h, from_ports, from_pos) =
                    node_port_cache.get(&edge.from).cloned().unwrap_or_else(|| {
                        (
                            140.0,
                            Vec::new(),
                            Pt::new(from_node.position.x, from_node.position.y),
                        )
                    });
                let to_pos = node_port_cache
                    .get(&edge.to)
                    .map(|(_, _, p)| *p)
                    .unwrap_or_else(|| Pt::new(to_node.position.x, to_node.position.y));
                let mut from_effective = from_node.clone();
                from_effective.position.x = from_pos.x;
                from_effective.position.y = from_pos.y;
                let mut to_effective = to_node.clone();
                to_effective.position.x = to_pos.x;
                to_effective.position.y = to_pos.y;

                let p0_world =
                    output_port_world(&from_effective, from_h, &from_ports, &edge.from_port);
                let p3_world = input_port_world(&to_effective);
                let p0 = camera.world_to_screen(p0_world);
                let p3 = camera.world_to_screen(p3_world);
                let cubic = WireCubic::between(p0, p3, 56.0 * camera.zoom);
                if !cubic.control_bbox().padded(28.0).intersects(vp_screen) {
                    continue;
                }
                let from_color = from_ports
                    .iter()
                    .find(|p| p.id == edge.from_port)
                    .map(|p| port_tone_color(p.tone, ui))
                    .unwrap_or_else(|| node_accent_color(&from_node.kind, ui));
                let to_color = node_accent_color(&to_node.kind, ui);
                let traced = trace.is_some_and(|t| t.edges.contains(&edge.id));
                let hovered =
                    self.interaction.is_none() && self.hovered_edge.as_ref() == Some(&edge.id);
                // Only show a wire midpoint pill for explicit edge labels or on hover, and only
                // when there is horizontal breathing room between the connected cards.
                let label = if hovered {
                    edge.label
                        .clone()
                        .or_else(|| Some(port_label_for_node(&from_node.kind, &edge.from_port)))
                } else if (p3.x - p0.x).abs() >= 54.0 {
                    edge.label.clone()
                } else {
                    None
                };
                wires_paint.push(PaintedWire {
                    edge_id: edge.id.clone(),
                    cubic,
                    from_color,
                    to_color,
                    label,
                    traced,
                    hovered,
                });
            }
        }
        drop(measured);

        // Compute live temporary wire during port drag.
        let temp_wire = match (&self.interaction, flow) {
            (Some(CanvasInteraction::WireDraw(wd)), Some(flow)) => {
                let target_world = wd
                    .snap_target
                    .as_ref()
                    .and_then(|tid| flow.node(tid))
                    .map(|n| {
                        let p = self.effective_node_pos(n);
                        Pt::new(p.x, p.y + PORT_IN_Y)
                    })
                    .unwrap_or(wd.cursor_world);
                let p0 = camera.world_to_screen(wd.start_world);
                let p3 = camera.world_to_screen(target_world);
                let invalid = wd.invalid_target.is_some();
                let color = if invalid {
                    ui.error
                } else if wd.snap_target.is_some() {
                    ui.success
                } else {
                    wd.from_color
                };
                Some(TempPaintedWire {
                    cubic: WireCubic::between(p0, p3, 52.0 * camera.zoom),
                    color,
                    snapped: wd.snap_target.is_some(),
                    invalid,
                })
            }
            _ => None,
        };

        // Cache screen wires and visible/world node bounds for hit-testing on mouse move.
        {
            let mut hit_cache = self.wire_hit_cache.borrow_mut();
            hit_cache.clear();
            for w in &wires_paint {
                hit_cache.push((w.edge_id.clone(), w.cubic));
            }
        }
        {
            let mut rects = self.node_hit_rects.borrow_mut();
            *rects = visible_rects.iter().map(|(_, r)| *r).collect();
        }
        {
            let mut world_rects = self.node_world_rects.borrow_mut();
            *world_rects = all_world_rects;
        }

        let has_trace = trace.is_some_and(|t| !t.edges.is_empty() || !t.nodes.is_empty());
        let pulse_phase =
            (trace.is_some_and(|t| t.running) && motion::enabled()).then_some(self.pulse_phase);
        let canvas_layer = self.build_backdrop_and_wires_canvas(
            bg,
            is_light,
            ui,
            camera,
            zones_paint.clone(),
            wires_paint.clone(),
            temp_wire,
            has_trace,
            pulse_phase,
        );

        // Title strips of larger groups first, so a group inside another draws its strip on top of
        // its parent's; a title that would land on one already placed moves right past it.
        let mut overlay_zones = zones_paint;
        overlay_zones.sort_by(|a, b| {
            let area = |zone: &PaintedZone| zone.world.width() * zone.world.height();
            area(b).total_cmp(&area(a))
        });
        let mut placed_titles: Vec<Rect> = Vec::new();
        for zone in &mut overlay_zones {
            let (width, height) = zone_title_size(&zone.title, camera.zoom);
            let mut title = Rect::from_xywh(zone.rect.min_x, zone.rect.min_y, width, height);
            while let Some(taken) = placed_titles.iter().find(|taken| taken.intersects(title)) {
                title = Rect::from_xywh(taken.max_x + 8.0, title.min_y, width, height);
            }
            zone.title_left = title.min_x.min(zone.rect.max_x - 24.0).max(zone.rect.min_x);
            placed_titles.push(title);
        }
        let zone_labels: Vec<AnyElement> = overlay_zones
            .into_iter()
            .flat_map(|zone| self.render_zone_overlay(zone, ui, cx))
            .collect();
        let marquee_rect = match &self.interaction {
            Some(CanvasInteraction::Marquee(m)) => Some(m.rect()),
            _ => None,
        };

        // Update hovered wire action box so moving the pointer onto `+` or `×` never drops hover.
        // Static wire pills live below node cards; hovered wire pills + `+`/`×` render ABOVE cards
        // in Layer 4 so adjacent cards never occlude the insertion/delete controls.
        let mut next_hover_actions_rect: Option<(EdgeId, Rect)> = None;
        let mut static_wire_pills: Vec<AnyElement> = Vec::new();
        let mut hovered_wire_pills: Vec<AnyElement> = Vec::new();
        for wire in wires_paint {
            if !wire.hovered && wire.label.is_none() {
                continue;
            }
            if !wire.hovered && camera.zoom < 0.45 && !wire.traced {
                continue;
            }
            let mid = wire.cubic.midpoint();
            let z = camera.zoom;
            let font_px = (10.5 * z).clamp(8.0, 14.0);
            let pill_bg = mix_opaque(ui.elevated, bg, 0.2);
            let border = if wire.traced {
                ui.accent
            } else if wire.hovered {
                ui.focus_border
            } else {
                ui.divider
            };
            let text_col = if wire.traced || wire.hovered {
                ui.foreground
            } else if has_trace {
                UiColors::tint(ui.text_muted, 0.45)
            } else {
                ui.text_muted
            };
            let label_w = wire
                .label
                .as_ref()
                .map(|l| (l.chars().count() as f32 * font_px * 0.58 + 16.0 * z).max(36.0))
                .unwrap_or(0.0);
            let actions_w = if wire.hovered { 50.0 } else { 0.0 };
            let gap_w = if wire.hovered && wire.label.is_some() {
                4.0
            } else {
                0.0
            };
            let est_w = (label_w + actions_w + gap_w).max(46.0);
            let est_h = if wire.hovered {
                24.0
            } else {
                (font_px + 8.0 * z).max(16.0)
            };
            let left_x = mid.x - est_w * 0.5;
            let top_y = mid.y - est_h * 0.5;
            if wire.hovered {
                next_hover_actions_rect = Some((
                    wire.edge_id.clone(),
                    Rect::from_xywh(left_x, top_y, est_w, est_h).padded(12.0),
                ));
            }

            let edge_id_insert = wire.edge_id.clone();
            let edge_id_delete = wire.edge_id.clone();
            let is_hovered = wire.hovered;

            let pill_el = div()
                .absolute()
                .left(px(left_x))
                .top(px(top_y))
                .flex()
                .items_center()
                .gap_1()
                .children(wire.label.map(|label| {
                    div()
                        .px(px((7.0 * z).max(4.0)))
                        .py(px((2.0 * z).max(1.0)))
                        .rounded(px((10.0 * z).max(6.0)))
                        .bg(pill_bg)
                        .border_1()
                        .border_color(border)
                        .text_size(px(font_px))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(text_col)
                        .whitespace_nowrap()
                        .child(label)
                }))
                .when(is_hovered, |row| {
                    let insert_grp =
                        SharedString::from(format!("wire-insert-grp-{}", wire.edge_id.0));
                    let delete_grp =
                        SharedString::from(format!("wire-delete-grp-{}", wire.edge_id.0));
                    row.child(
                        div()
                            .id(SharedString::from(format!(
                                "wire-insert-{}",
                                wire.edge_id.0
                            )))
                            .group(insert_grp.clone())
                            .size(px(22.))
                            .rounded_full()
                            .bg(ui.elevated)
                            .border_1()
                            .border_color(ui.elevated_border)
                            .shadow(ui::island_shadow(ui))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.accent).border_color(ui.accent))
                            .tooltip(ui::tooltip(tr("Insert block into wire"), None))
                            .child(
                                icon(IconName::Plus, ui.foreground)
                                    .size(px(12.))
                                    .group_hover(insert_grp, move |s| s.text_color(ui.on_accent)),
                            )
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_block_picker(Some(edge_id_insert.clone()), window, cx);
                            })),
                    )
                    .child(
                        div()
                            .id(SharedString::from(format!(
                                "wire-delete-{}",
                                wire.edge_id.0
                            )))
                            .group(delete_grp.clone())
                            .size(px(22.))
                            .rounded_full()
                            .bg(ui.elevated)
                            .border_1()
                            .border_color(ui.elevated_border)
                            .shadow(ui::island_shadow(ui))
                            .flex()
                            .items_center()
                            .justify_center()
                            .cursor_pointer()
                            .hover(move |s| s.bg(ui.error).border_color(ui.error))
                            .tooltip(ui::tooltip(tr("Remove connection"), None))
                            .child(
                                icon(IconName::Close, ui.foreground)
                                    .size(px(11.))
                                    .group_hover(delete_grp, move |s| s.text_color(ui.on_accent)),
                            )
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.remove_edge(edge_id_delete.clone(), cx);
                            })),
                    )
                })
                .into_any_element();

            if is_hovered {
                hovered_wire_pills.push(pill_el);
            } else {
                static_wire_pills.push(pill_el);
            }
        }
        *self.hovered_wire_actions_rect.borrow_mut() = next_hover_actions_rect;

        let node_elements: Vec<AnyElement> = match flow {
            Some(flow) => visible_nodes
                .into_iter()
                .map(|(node, h, ports)| {
                    self.render_node_card(flow, node, h, &ports, trace, kill_switch, style, ui, cx)
                        .into_any_element()
                })
                .collect(),
            None => Vec::new(),
        };

        let show_empty_card = flow.is_none_or(|f| f.nodes.is_empty());

        div()
            .id("flows-canvas-viewport")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(bg)
            .when(kill_switch, |el| {
                el.border_2().border_color(UiColors::tint(ui.error, 0.48))
            })
            .when(!kill_switch && is_catalog_dragging, |el| {
                el.border_2().border_color(UiColors::tint(ui.accent, 0.45))
            })
            .when(is_panning, |el| el.cursor_grabbing())
            .when(is_dragging_wire, |el| el.cursor_crosshair())
            .when(!is_panning && !is_dragging_wire, |el| el.cursor_grab())
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_canvas_mouse_down))
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(Self::on_canvas_right_mouse_down),
            )
            .on_scroll_wheel(cx.listener(Self::on_canvas_wheel))
            .on_pinch(cx.listener(Self::on_canvas_pinch))
            // Layer 1: dot grid + dashed zones + gradient Bezier wires + temp drag wire + run pulse
            .child(canvas_layer)
            // Layer 2: zone headers & static wire midpoint pills
            .children(zone_labels)
            .children(static_wire_pills)
            // Layer 3: interactive draggable semantic node cards
            .children(node_elements)
            // Layer 4: hovered wire label + `+` / `×` controls floating above cards
            .children(hovered_wire_pills)
            // Layer 5: the ⇧-drag selection marquee
            .children(marquee_rect.map(|r| {
                div()
                    .absolute()
                    .left(px(r.min_x))
                    .top(px(r.min_y))
                    .w(px(r.width()))
                    .h(px(r.height()))
                    .rounded(px(RADIUS_SM))
                    .border_1()
                    .border_color(UiColors::tint(ui.accent, 0.7))
                    .bg(UiColors::tint(ui.accent, 0.08))
            }))
            // Empty canvas card when no flows exist or a flow has zero nodes
            .when(show_empty_card, |stage| {
                stage.child(self.render_empty_canvas_card(flow.is_some(), metrics, style, ui, cx))
            })
    }

    #[allow(clippy::too_many_arguments)]
    fn build_backdrop_and_wires_canvas(
        &self,
        bg: Hsla,
        is_light: bool,
        ui: UiColors,
        camera: CanvasCamera,
        zones: Vec<PaintedZone>,
        wires: Vec<PaintedWire>,
        temp_wire: Option<TempPaintedWire>,
        has_trace: bool,
        pulse_phase: Option<f32>,
    ) -> AnyElement {
        let viewport_cell = self.viewport_bounds.clone();
        canvas(
            move |bounds, _window, _cx| {
                viewport_cell.set(bounds);
                bounds
            },
            move |bounds, _, window, _cx| {
                paint_canvas_scene(
                    bounds,
                    bg,
                    is_light,
                    ui,
                    camera,
                    &zones,
                    &wires,
                    temp_wire,
                    has_trace,
                    pulse_phase,
                    window,
                );
            },
        )
        .absolute()
        .inset_0()
        .size_full()
        .into_any_element()
    }

    /// Renders one semantic node card on the canvas with draggable card body, interactive port
    /// handles, and live height measurement.
    #[allow(clippy::too_many_arguments)]
    fn render_node_card(
        &self,
        flow: &Flow,
        node: &Node,
        node_h: f32,
        ports: &[OutputPortSpec],
        trace: Option<&ResolvedTrace>,
        kill_switch: bool,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let z = self.camera.zoom;
        let world_pos = self.effective_node_pos(node);
        let screen = self.camera.world_to_screen(world_pos);
        let card_w = NODE_WIDTH * z;
        let radius = (12.0 * z).clamp(4.0, 18.0);
        let accent = node_accent_color(&node.kind, ui);
        let is_trigger = matches!(node.kind, NodeKind::Trigger(_));
        let is_selected = self.is_node_selected(&node.id);
        let is_dragging_this = matches!(
            &self.interaction,
            Some(CanvasInteraction::NodeDrag(d)) if d.node_id == node.id && d.moved
        );
        let is_wire_snap_target = matches!(
            &self.interaction,
            Some(CanvasInteraction::WireDraw(wd)) if wd.snap_target.as_ref() == Some(&node.id)
        );
        let is_wire_invalid_target = matches!(
            &self.interaction,
            Some(CanvasInteraction::WireDraw(wd))
                if wd.invalid_target.as_ref().is_some_and(|(id, _)| id == &node.id)
        );
        let is_live_flow = flow.enabled && !kill_switch;
        let has_trace = trace.is_some_and(|t| !t.nodes.is_empty());
        let node_trace = trace.and_then(|t| t.nodes.get(&node.id));
        let dimmed = has_trace && node_trace.is_none();

        let (border_color, ring_shadow) = if is_wire_snap_target {
            (ui.success, Some(UiColors::tint(ui.success, 0.34)))
        } else if is_wire_invalid_target {
            (ui.error, Some(UiColors::tint(ui.error, 0.32)))
        } else if let Some(badge) = node_trace {
            match badge.state {
                LiveNodeState::Running => (ui.accent, Some(UiColors::tint(ui.accent, 0.34))),
                LiveNodeState::Done { .. } => (
                    UiColors::tint(ui.success, 0.65),
                    Some(UiColors::tint(ui.success, 0.20)),
                ),
                LiveNodeState::WaitingApproval | LiveNodeState::Paused => (
                    UiColors::tint(ui.warning, 0.85),
                    Some(UiColors::tint(ui.warning, 0.26)),
                ),
                LiveNodeState::Rejected | LiveNodeState::Failed => (
                    UiColors::tint(ui.error, 0.85),
                    Some(UiColors::tint(ui.error, 0.24)),
                ),
            }
        } else if is_selected || is_dragging_this {
            (ui.accent, Some(ui.focus_ring))
        } else {
            (ui.elevated_border, None)
        };

        let mut shadows = Vec::new();
        if let Some(ring) = ring_shadow {
            shadows.push(BoxShadow {
                color: ring,
                offset: point(px(0.), px(0.)),
                blur_radius: px(0.),
                spread_radius: px((3.0 * z).clamp(1.5, 4.0)),
            });
        }
        if style == UiStyle::Islands {
            shadows.push(BoxShadow {
                color: UiColors::tint(ui.shadow, 0.34),
                offset: point(px(0.), px(2. * z)),
                blur_radius: px(6. * z),
                spread_radius: px(0.),
            });
            shadows.push(BoxShadow {
                color: UiColors::tint(ui.shadow, 0.45),
                offset: point(px(0.), px(10. * z)),
                blur_radius: px(24. * z),
                spread_radius: px(-6. * z),
            });
        } else {
            shadows.push(BoxShadow {
                color: UiColors::tint(ui.shadow, 0.16),
                offset: point(px(0.), px(2. * z)),
                blur_radius: px(6. * z),
                spread_radius: px(0.),
            });
        }

        let card_bg = Hsla {
            a: 0.96,
            ..ui.elevated
        };
        let port_bg = canvas_bg(ui);
        let port_size = (PORT_RADIUS * 2.0 * z).clamp(7.0, 18.0);
        let port_hit = (port_size + 10.0).max(18.0);
        let port_border = (2.0 * z).clamp(1.0, 3.0);

        // Measure actual rendered height after GPUI layout so output wires stay dead-center.
        let heights_ref = Rc::clone(&self.measured_heights);
        let measured_id = node.id.clone();
        let zoom_for_measure = z.max(0.01);
        let height_tracker = canvas(
            move |bounds, window, _cx| {
                let measured_world_h = f32::from(bounds.size.height) / zoom_for_measure;
                if measured_world_h.is_finite() && measured_world_h >= 40.0 {
                    let mut map = heights_ref.borrow_mut();
                    let changed = map
                        .get(&measured_id)
                        .is_none_or(|prev| (*prev - measured_world_h).abs() > 1.5);
                    if changed {
                        map.insert(measured_id.clone(), measured_world_h);
                        window.refresh();
                    }
                }
            },
            |_, _, _, _| {},
        )
        .absolute()
        .inset_0();

        let node_id_drag = node.id.clone();
        let node_header_icon = self.render_node_header_icon(node, trace, accent, z, ui, cx);
        let extra_widget = self.render_node_extra_widget(flow, node, trace, z, ui, cx);
        let chips = self.render_node_chips(flow, node, z, ui, cx);

        // Everything laid out inside the card scales exactly with the zoom — no floors, no caps —
        // so the card's world height is the same at every zoom and zoomed-out cards never grow
        // into their neighbours. Below `COMPACT_ZOOM` the compact face takes over the text.
        let cat_font = 10.0 * z;
        let title_font = 13.0 * z;
        let desc_font = 11.5 * z;
        let port_font = 11.0 * z;
        let compact = z < COMPACT_ZOOM;
        let compact_face = compact.then(|| {
            let icon = self.render_node_header_icon(node, trace, accent, COMPACT_ICON_ZOOM, ui, cx);
            let card_h = node_h * z;
            let room = card_h - COMPACT_PAD * 2.0 - COMPACT_HEAD_H - COMPACT_GAP;
            let lines = (room / COMPACT_TITLE_LINE).floor().clamp(1.0, 4.0) as usize;
            div()
                .absolute()
                .inset_0()
                .pl(px(COMPACT_PAD))
                .pr(px(COMPACT_PAD + 4.0))
                .py(px(COMPACT_PAD))
                .overflow_hidden()
                .flex()
                .flex_col()
                .gap(px(COMPACT_GAP))
                .child(
                    div()
                        .h(px(COMPACT_HEAD_H))
                        .flex()
                        .items_center()
                        .gap(px(4.0))
                        .child(icon)
                        .child(
                            div()
                                .min_w_0()
                                .truncate()
                                .text_size(px(COMPACT_CATEGORY_PX))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(accent)
                                .child(node_category_label(&node.kind).to_uppercase()),
                        ),
                )
                .child(
                    div()
                        .text_size(px(COMPACT_TITLE_PX))
                        .line_height(px(COMPACT_TITLE_LINE))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(ui.foreground)
                        .line_clamp(lines)
                        .child(node.title.clone()),
                )
        });

        // Compute world anchor for every output port so dragging from a port starts dead-center.
        let mut node_effective = node.clone();
        node_effective.position.x = world_pos.x;
        node_effective.position.y = world_pos.y;

        let inner_card = div()
            .relative()
            .w_full()
            .rounded(px(radius))
            .bg(card_bg)
            .border_1()
            .border_color(border_color)
            .shadow(shadows)
            .flex()
            .flex_col()
            .child(height_tracker)
            // Header
            .child(
                div()
                    .when(compact, |d| d.invisible())
                    .px(px(11.0 * z))
                    .pt(px(9.0 * z))
                    .pb(px(8.0 * z))
                    .border_b_1()
                    .border_color(ui.divider)
                    .flex()
                    .items_center()
                    .gap(px(9.0 * z))
                    .child(node_header_icon)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(px(1.5 * z))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap(px(4.0 * z))
                                    .text_size(px(cat_font))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .child(
                                        div()
                                            .text_color(accent)
                                            .child(node_category_label(&node.kind).to_uppercase()),
                                    )
                                    .child(div().text_color(ui.dim).child("·"))
                                    .child(
                                        div()
                                            .truncate()
                                            .text_color(ui.dim)
                                            .child(node_source_label(&node.kind, cx)),
                                    )
                                    .when(is_trigger && is_live_flow, |row| {
                                        row.child(
                                            div()
                                                .ml_auto()
                                                .flex_none()
                                                .flex()
                                                .items_center()
                                                .gap(px(3.5 * z))
                                                .text_color(ui.success)
                                                .font_weight(FontWeight::MEDIUM)
                                                .child(
                                                    div()
                                                        .size(px(5.5 * z))
                                                        .rounded_full()
                                                        .bg(ui.success),
                                                )
                                                .when(z >= 0.56, |pill| {
                                                    pill.child(tr("Listening"))
                                                }),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .truncate()
                                    .text_size(px(title_font))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(ui.foreground)
                                    .child(node.title.clone()),
                            ),
                    ),
            )
            // Body (description + semantic widget + chips)
            .child(
                div()
                    .when(compact, |d| d.invisible())
                    .px(px(11.0 * z))
                    .py(px(8.0 * z))
                    .flex()
                    .flex_col()
                    .gap(px(7.0 * z))
                    .when(!node.description.is_empty(), |body| {
                        body.child(
                            div()
                                .text_size(px(desc_font))
                                .line_height(px(desc_font * 1.38))
                                .text_color(ui.text_muted)
                                .child(node.description.clone()),
                        )
                    })
                    .children(extra_widget)
                    .when(!chips.is_empty(), |body| {
                        body.child(div().flex().flex_wrap().gap(px(4.0 * z)).children(chips))
                    }),
            )
            // Output ports footer (each port dot is draggable to draw a wire)
            .when(!ports.is_empty(), |card| {
                card.child(
                    div()
                        .border_t_1()
                        .border_color(if compact {
                            gpui::transparent_black()
                        } else {
                            ui.divider
                        })
                        .px(px(11.0 * z))
                        .pt(px(PORT_TOP_PAD * z))
                        .pb(px(PORT_BOTTOM_PAD * z))
                        .flex()
                        .flex_col()
                        .gap(px(PORT_ROW_GAP * z))
                        .children(ports.iter().map(|port| {
                            let pcol = port_tone_color(port.tone, ui);
                            let from_node = node.id.clone();
                            let from_port = port.id.clone();
                            let anchor_world =
                                output_port_world(&node_effective, node_h, ports, &port.id);
                            div()
                                .relative()
                                .h(px(PORT_ROW_H * z))
                                .flex()
                                .items_center()
                                .justify_end()
                                .pr(px(3.0 * z))
                                .text_size(px(port_font))
                                .text_color(ui.text_muted)
                                .child(
                                    div()
                                        .when(compact, |d| d.invisible())
                                        .child(port_label_for_node(&node.kind, &port.id)),
                                )
                                // Interactive port hit area perched cleanly on the right edge
                                .child(
                                    div()
                                        .id(SharedString::from(format!(
                                            "port-out-{}-{}",
                                            node.id.0, port.id
                                        )))
                                        .absolute()
                                        .right(px(-(11.0 * z + port_hit * 0.5)))
                                        .top(px((PORT_ROW_H * z - port_hit) * 0.5))
                                        .size(px(port_hit))
                                        .flex()
                                        .items_center()
                                        .justify_center()
                                        .cursor_crosshair()
                                        .tooltip(ui::tooltip(tr("Drag to connect"), None))
                                        .on_mouse_down(
                                            MouseButton::Left,
                                            cx.listener(move |this, _, window, cx| {
                                                cx.stop_propagation();
                                                window.focus(&this.focus_handle);
                                                this.start_wire_draw(
                                                    from_node.clone(),
                                                    from_port.clone(),
                                                    pcol,
                                                    anchor_world,
                                                    cx,
                                                );
                                            }),
                                        )
                                        .child(
                                            div()
                                                .size(px(port_size))
                                                .rounded_full()
                                                .bg(port_bg)
                                                .border(px(port_border))
                                                .border_color(pcol),
                                        ),
                                )
                        })),
                )
            })
            .children(compact_face);

        // For terminal PluginAction nodes with no outgoing ports yet, expose a subtle right-edge
        // port handle at `PORT_IN_Y` so the user can still chain downstream blocks (e.g. Notify).
        let terminal_port_handle = if ports.is_empty()
            && let NodeKind::PluginAction(cfg) = &node.kind
        {
            let from_node = node.id.clone();
            let from_port = cfg.output_port.clone();
            let anchor_world = Pt::new(world_pos.x + NODE_WIDTH, world_pos.y + PORT_IN_Y);
            let pcol = ui.success;
            Some(
                div()
                    .id(SharedString::from(format!("port-out-term-{}", node.id.0)))
                    .absolute()
                    .right(px(-port_hit * 0.5))
                    .top(px(PORT_IN_Y * z - port_hit * 0.5))
                    .size(px(port_hit))
                    .flex()
                    .items_center()
                    .justify_center()
                    .cursor_crosshair()
                    .tooltip(ui::tooltip(tr("Drag to connect"), None))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            window.focus(&this.focus_handle);
                            this.start_wire_draw(
                                from_node.clone(),
                                from_port.clone(),
                                pcol,
                                anchor_world,
                                cx,
                            );
                        }),
                    )
                    .child(
                        div()
                            .size(px(port_size))
                            .rounded_full()
                            .bg(port_bg)
                            .border(px(port_border))
                            .border_color(if is_selected { pcol } else { ui.dim }),
                    ),
            )
        } else {
            None
        };

        div()
            .id(SharedString::from(format!("canvas-node-{}", node.id.0)))
            .absolute()
            .left(px(screen.x))
            .top(px(screen.y))
            .w(px(card_w))
            .when(is_dragging_this, |el| el.cursor_grabbing())
            .when(!is_dragging_this, |el| el.cursor_grab())
            .when(dimmed, |el| el.opacity(0.42))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, event: &MouseDownEvent, window, cx| {
                    cx.stop_propagation();
                    this.on_node_mouse_down(node_id_drag.clone(), world_pos, event, window, cx);
                }),
            )
            .child(inner_card)
            // Semantic accent border following the card's exact rounded corner SDF (quarter-ellipse
            // in GPUI's quad shader): left accent bar for Triggers, top stripe for all other kinds.
            .child(
                div()
                    .absolute()
                    .inset_0()
                    .rounded(px(radius))
                    .when(is_trigger, |bar| {
                        bar.border_l(px((3.0 * z).clamp(2.0, 5.0)))
                    })
                    .when(!is_trigger, |bar| {
                        bar.border_t(px((2.5 * z).clamp(1.5, 4.0)))
                    })
                    .border_color(accent),
            )
            // Input port dot on the left border (all non-trigger nodes)
            .when(!is_trigger, |wrap| {
                wrap.child(
                    div()
                        .absolute()
                        .left(px(-port_size * 0.5))
                        .top(px(PORT_IN_Y * z - port_size * 0.5))
                        .size(px(port_size))
                        .rounded_full()
                        .bg(port_bg)
                        .border(px(port_border))
                        .border_color(if is_wire_snap_target {
                            ui.success
                        } else if is_wire_invalid_target {
                            ui.error
                        } else if is_selected {
                            ui.accent
                        } else {
                            ui.dim
                        }),
                )
            })
            // Optional terminal right-edge output port handle for chaining PluginActions
            .children(terminal_port_handle)
            // Floating trace status pill perched at top-right of the card
            .children(node_trace.map(|badge| render_trace_pill(badge, z, ui)))
    }

    fn render_node_header_icon(
        &self,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        accent: Hsla,
        z: f32,
        ui: UiColors,
        cx: &App,
    ) -> AnyElement {
        let tile = 28.0 * z;
        let glyph = 15.0 * z;
        if let NodeKind::Agent(cfg) = &node.kind {
            if !cfg.branches.is_empty() && cfg.max_turns <= 1 {
                return div()
                    .flex_none()
                    .size(px(tile))
                    .rounded_full()
                    .bg(ui.accent_soft)
                    .border_1()
                    .border_color(UiColors::tint(ui.accent, 0.38))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(IconName::Bolt, ui.accent_text).size(px(glyph)))
                    .into_any_element();
            }
            // Circular agent avatar: specific agent brand, traced chosen agent, or multi-agent auto.
            let chosen_id = match &cfg.agent {
                AgentSelection::Specific { agent_id } => Some(agent_id.as_str()),
                AgentSelection::FromRouter => trace.and_then(|t| t.selected_agent.as_deref()),
            };
            if let Some(agent_id) = chosen_id
                && let Some(desc) = crate::agent_registry::descriptor(agent_id, cx)
            {
                let brand = icons::agent_brand_color(desc.brand_color);
                if matches!(desc.icon, flux_agent::AgentIcon::Claude) {
                    return div()
                        .flex_none()
                        .size(px(tile))
                        .rounded_full()
                        .bg(ui.claude)
                        .flex()
                        .items_center()
                        .justify_center()
                        .child(icon(IconName::Claude, ui.on_accent).size(px(glyph)))
                        .into_any_element();
                }
                return div()
                    .flex_none()
                    .size(px(tile))
                    .rounded_full()
                    .bg(UiColors::tint(brand, 0.18))
                    .border_1()
                    .border_color(UiColors::tint(brand, 0.36))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icons::agent_brand_icon(&desc, glyph))
                    .into_any_element();
            }
            return div()
                .flex_none()
                .size(px(tile))
                .rounded_full()
                .bg(ui.accent_soft)
                .border_1()
                .border_color(UiColors::tint(ui.accent, 0.38))
                .flex()
                .items_center()
                .justify_center()
                .child(icon(IconName::Agents, ui.accent_text).size(px(glyph)))
                .into_any_element();
        }

        div()
            .flex_none()
            .size(px(tile))
            .rounded(px((8.0 * z).clamp(4.0, 12.0)))
            .bg(UiColors::tint(accent, 0.16))
            .flex()
            .items_center()
            .justify_center()
            .child(icon(node_icon_name(&node.kind), accent).size(px(glyph)))
            .into_any_element()
    }

    fn node_has_extra_banner(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> bool {
        match &node.kind {
            NodeKind::QuotaRouter(cfg) => self.quota_region_banner(cfg, cx).is_some(),
            NodeKind::Agent(_) => self.agent_node_live_info(flow, node, trace, cx).is_some(),
            _ => false,
        }
    }

    fn render_node_extra_widget(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        z: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        match &node.kind {
            NodeKind::QuotaRouter(cfg) => Some(self.render_quota_node_widget(cfg, z, ui, cx)),
            NodeKind::Agent(_) => self
                .agent_node_live_info(flow, node, trace, cx)
                .map(|info| self.render_agent_live_strip(&flow.id, info, z, ui, cx)),
            _ => None,
        }
    }

    fn render_quota_node_widget(
        &self,
        cfg: &flux_flow::QuotaRouterConfig,
        z: f32,
        ui: UiColors,
        cx: &App,
    ) -> AnyElement {
        let font_px = 10.5 * z;
        let radius = (8.0 * z).clamp(4.0, 11.0);
        let region_banner = self.quota_region_banner(cfg, cx);

        let meter_box = div()
            .p(px(7.0 * z))
            .rounded(px(radius))
            .bg(ui.input_background)
            .border_1()
            .border_color(ui.divider)
            .flex()
            .flex_col()
            .gap(px(5.0 * z))
            .children(cfg.agents.iter().map(|cand| {
                let desc = crate::agent_registry::descriptor(&cand.agent_id, cx);
                let name = desc
                    .as_ref()
                    .map(|d| short_agent_name(d.id.as_str(), &d.name))
                    .unwrap_or_else(|| cand.agent_id.clone());
                let brand = desc
                    .as_ref()
                    .map(|d| {
                        if matches!(d.icon, flux_agent::AgentIcon::Claude) {
                            ui.claude
                        } else {
                            icons::agent_brand_color(d.brand_color)
                        }
                    })
                    .unwrap_or(ui.accent);
                let limits = claude::limits_for(&cand.agent_id, cx);
                let five_h = limits.and_then(|l| l.five_hour.as_ref());
                let pct = five_h.map(|w| claude::percent(w.utilization));
                let cap = 100u8.saturating_sub(cand.reserve_5h_pct);
                let blocked = matches!(
                    region_guard::verdict_for(&cand.agent_id, cx),
                    Verdict::Blocked(_) | Verdict::Unknown(_)
                );
                let bar_fraction = pct.map_or(0.0, |p| (p as f32 / 100.0).clamp(0.0, 1.0));
                let cap_fraction = (cap as f32 / 100.0).clamp(0.05, 0.98);
                let fill_color = if blocked {
                    ui.error
                } else {
                    match five_h.map(|w| claude::limit_level(w.utilization)) {
                        Some(LimitLevel::Critical) => ui.error,
                        Some(LimitLevel::Warning) => ui.warning,
                        _ => brand,
                    }
                };
                let right_text = if blocked {
                    tr("Paused").to_string()
                } else if let Some(p) = pct {
                    format!("{p}% / {cap}%")
                } else {
                    format!("— / {cap}%")
                };

                div()
                    .flex()
                    .items_center()
                    .gap(px(6.0 * z))
                    .text_size(px(font_px))
                    .child(
                        div()
                            .flex_none()
                            .min_w(px(44.0 * z))
                            .whitespace_nowrap()
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(if blocked { ui.error } else { brand })
                            .child(name),
                    )
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .h(px(5.0 * z))
                            .rounded(px(3.0 * z))
                            .bg(ui.divider)
                            .child(
                                div()
                                    .h_full()
                                    .w(gpui::relative(bar_fraction))
                                    .rounded(px(3.0 * z))
                                    .bg(fill_color),
                            )
                            // Warning tick showing the 5h quota cap (100% - reserve)
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .left(gpui::relative(cap_fraction))
                                    .w(px((2.0 * z).clamp(1.0, 3.0)))
                                    .bg(ui.warning),
                            ),
                    )
                    .child(
                        div()
                            .flex_none()
                            .whitespace_nowrap()
                            .text_color(if blocked { ui.error } else { ui.text_muted })
                            .child(right_text),
                    )
            }));

        div()
            .flex()
            .flex_col()
            .gap(px(6.0 * z))
            .child(meter_box)
            .children(region_banner.map(|(is_err, text)| {
                let tone = if is_err { ui.error } else { ui.warning };
                div()
                    .px(px(8.0 * z))
                    .py(px(5.0 * z))
                    .rounded(px((7.0 * z).clamp(4.0, 10.0)))
                    .bg(UiColors::tint(tone, 0.13))
                    .border_1()
                    .border_color(UiColors::tint(tone, 0.36))
                    .flex()
                    .items_center()
                    .gap(px(5.0 * z))
                    .text_size(px(10.5 * z))
                    .text_color(tone)
                    .child(icon(IconName::Warning, tone).size(px(12.0 * z)))
                    .child(div().flex_1().min_w_0().child(text))
            }))
            .into_any_element()
    }

    /// Evaluates live `RegionGuard` verdicts across candidate agents of a `QuotaRouter` node.
    fn quota_region_banner(
        &self,
        cfg: &flux_flow::QuotaRouterConfig,
        cx: &App,
    ) -> Option<(bool, String)> {
        if cfg.agents.is_empty() {
            return None;
        }
        let mut blocked_agents: Vec<(String, Option<String>)> = Vec::new();
        let mut allowed_any = false;
        let mut checking_any = false;

        for cand in &cfg.agents {
            let enabled = crate::settings::agent_config(&cand.agent_id, cx).enabled;
            if !enabled {
                continue;
            }
            match region_guard::verdict_for(&cand.agent_id, cx) {
                Verdict::Off | Verdict::Allowed(_) => allowed_any = true,
                Verdict::Checking => checking_any = true,
                Verdict::Blocked(check) => {
                    blocked_agents.push((cand.agent_id.clone(), Some(check.location.country)));
                }
                Verdict::Unknown(_) => {
                    blocked_agents.push((cand.agent_id.clone(), None));
                }
            }
        }

        if blocked_agents.is_empty() {
            return None;
        }
        let country = blocked_agents.iter().find_map(|(_, c)| c.clone());
        if !allowed_any && !checking_any {
            let msg = match country {
                Some(code) => trf("Country {0}: paused until route returns", &[&code]),
                None => tr("Blocked by country check").to_string(),
            };
            Some((true, msg))
        } else {
            let first = blocked_agents
                .first()
                .map(|(id, _)| {
                    crate::agent_registry::descriptor(id, cx)
                        .map(|d| short_agent_name(d.id.as_str(), &d.name))
                        .unwrap_or_else(|| id.clone())
                })
                .unwrap_or_default();
            let msg = match country {
                Some(code) => trf("{0} paused ({1}) · failover ready", &[&first, &code]),
                None => trf("{0} paused by country check", &[&first]),
            };
            Some((false, msg))
        }
    }

    fn agent_node_live_info(
        &self,
        flow: &Flow,
        node: &Node,
        trace: Option<&ResolvedTrace>,
        cx: &App,
    ) -> Option<AgentLiveStripInfo> {
        let model = self.model(cx)?;
        let m = model.read(cx);
        if let Some(active) = m.active_node_activity(&flow.id, &node.id, cx) {
            return Some(AgentLiveStripInfo {
                label: active.label,
                working: active.working,
                chat_target: active.session_id.map(|session_id| AgentStepSession {
                    node_id: node.id.clone(),
                    agent_id: active.agent_id,
                    session_id,
                    cwd: None,
                }),
            });
        }
        // Surface the matching real run's session only if that run actually visited this node
        // (never fall back to an unrelated older run during a Dry Run or for off-path nodes).
        let run_entry = if let Some(t) = trace {
            if t.is_dry_run {
                None
            } else {
                t.run_id.as_ref().and_then(|rid| {
                    m.recent_runs()
                        .iter()
                        .find(|r| &r.run_id == rid && r.path.contains(&node.id))
                })
            }
        } else {
            m.recent_runs().iter().rev().find(|r| {
                r.flow_id == flow.id && r.session_id.is_some() && r.path.contains(&node.id)
            })
        };
        let is_agent = |id: &NodeId| {
            flow.nodes
                .iter()
                .any(|n| &n.id == id && matches!(n.kind, NodeKind::Agent(_)))
        };
        if let Some(entry) = run_entry
            && let Some(step) = entry
                .agent_steps_or_legacy(is_agent)
                .into_iter()
                .find(|step| step.node_id == node.id)
        {
            let dur_ms = entry
                .step_durations_ms
                .iter()
                .find(|(nid, _)| nid == &node.id)
                .map(|(_, ms)| *ms)
                .unwrap_or(0);
            let label = if dur_ms > 0 {
                trf("Done · {0}", &[&format_duration_ms(dur_ms)])
            } else {
                tr("Completed").to_string()
            };
            return Some(AgentLiveStripInfo {
                label,
                working: false,
                chat_target: Some(step),
            });
        }
        None
    }

    fn render_agent_live_strip(
        &self,
        flow_id: &FlowId,
        info: AgentLiveStripInfo,
        z: f32,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let font_px = 10.5 * z;
        let dot_px = 6.0 * z;
        let dot_color = if info.working { ui.accent } else { ui.success };

        div()
            .px(px(8.0 * z))
            .py(px(5.0 * z))
            .rounded(px((7.0 * z).clamp(4.0, 10.0)))
            .bg(ui.accent_soft)
            .border_1()
            .border_color(UiColors::tint(ui.accent, 0.28))
            .flex()
            .items_center()
            .gap(px(6.0 * z))
            .text_size(px(font_px))
            .child(
                div()
                    .flex_none()
                    .size(px(dot_px))
                    .rounded_full()
                    .bg(dot_color),
            )
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .truncate()
                    .text_color(ui.foreground)
                    .child(info.label),
            )
            .children(info.chat_target.map(|step| {
                let sid_key = step.session_id.clone();
                let flow_id = flow_id.clone();
                div()
                    .id(SharedString::from(format!("node-open-chat-{sid_key}")))
                    .flex_none()
                    .px(px(4.0 * z))
                    .py(px(1.0 * z))
                    .rounded(px(4.0 * z))
                    .text_color(ui.accent_text)
                    .font_weight(FontWeight::SEMIBOLD)
                    .cursor_pointer()
                    .hover(move |s| s.bg(UiColors::tint(ui.accent, 0.20)))
                    .child(tr("Chat ↗"))
                    .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                    .on_click(cx.listener(move |this, _, window, cx| {
                        cx.stop_propagation();
                        this.open_step_chat(&flow_id, step.clone(), window, cx);
                    }))
            }))
            .into_any_element()
    }

    fn render_node_chips(
        &self,
        flow: &Flow,
        node: &Node,
        z: f32,
        ui: UiColors,
        cx: &App,
    ) -> Vec<AnyElement> {
        let mut chips = Vec::new();
        // The bound chats (plugin API 0.9): nothing for «all».
        let targets = self.targets_by_plugin(flow, cx);
        if let Some((text, private)) =
            super::targets::node_target_chip(flow, &node.kind, &targets, cx)
        {
            chips.push(node_chip(
                Some(if private {
                    IconName::Hidden
                } else {
                    IconName::Chat
                }),
                text,
                Some(if private { ui.violet } else { ui.info }),
                z,
                ui,
            ));
        }
        match &node.kind {
            NodeKind::Trigger(cfg) => {
                if cfg.plugin_id == flux_flow::TIMER_PLUGIN_ID {
                    let sched = format_timer_chip_label(&cfg.trigger_id, &cfg.settings);
                    chips.push(node_chip(
                        Some(IconName::Clock),
                        sched,
                        Some(ui.info),
                        z,
                        ui,
                    ));
                } else {
                    chips.push(node_chip(None, trigger_label(&cfg.trigger_id), None, z, ui));
                    if cfg.filter_self {
                        chips.push(node_chip(None, tr("Ignore own"), None, z, ui));
                    }
                }
                let pause_lbl = match cfg.pause_policy {
                    PausePolicy::QueueAndRun => tr("Queue on pause"),
                    PausePolicy::WaitUntilStaleThenDigest { .. } => tr("30m → digest"),
                    PausePolicy::DropWhilePaused => tr("Skip on pause"),
                };
                chips.push(node_chip(None, pause_lbl, None, z, ui));
            }
            NodeKind::Guard(cfg) => {
                if cfg.cooldown_secs > 0 {
                    chips.push(node_chip(
                        None,
                        trf("Cooldown {0}s", &[&cfg.cooldown_secs.to_string()]),
                        None,
                        z,
                        ui,
                    ));
                }
                if cfg.max_streak > 0 {
                    chips.push(node_chip(
                        None,
                        trf("≤ {0} in a row", &[&cfg.max_streak.to_string()]),
                        Some(ui.warning),
                        z,
                        ui,
                    ));
                }
                if let Some(q) = cfg.quiet_hours {
                    chips.push(node_chip(
                        Some(IconName::Moon),
                        format!(
                            "{:02}:{:02}–{:02}:{:02}",
                            q.start_hour, q.start_minute, q.end_hour, q.end_minute
                        ),
                        Some(ui.violet),
                        z,
                        ui,
                    ));
                }
                if cfg.condition.is_some() {
                    chips.push(node_chip(
                        Some(IconName::Filter),
                        tr("Condition"),
                        Some(ui.info),
                        z,
                        ui,
                    ));
                }
            }
            NodeKind::QuotaRouter(cfg) => {
                if cfg.keep_awake {
                    chips.push(node_chip(
                        Some(IconName::Bolt),
                        tr("Keep awake"),
                        Some(ui.success),
                        z,
                        ui,
                    ));
                }
            }
            NodeKind::Agent(cfg) => {
                let project_label =
                    cfg.project_override
                        .clone()
                        .unwrap_or_else(|| match &flow.scope {
                            FlowScope::Global => tr("Global").to_string(),
                            FlowScope::Project { project_id, .. } => project_id.clone(),
                            FlowScope::ProjectGroup { group_id } => group_id.clone(),
                        });
                chips.push(node_chip(
                    Some(IconName::Folder),
                    project_label,
                    None,
                    z,
                    ui,
                ));
                let (sandbox_lbl, sandbox_col) = match cfg.sandbox {
                    SandboxProfile::ReadOnly => (tr("Read-only"), Some(ui.success)),
                    SandboxProfile::Plan => (tr("Plan"), Some(ui.info)),
                    SandboxProfile::WorktreeCode => (tr("Worktree + code"), Some(ui.warning)),
                };
                chips.push(node_chip(None, sandbox_lbl, sandbox_col, z, ui));
                match &cfg.agent {
                    // Pinned after a router: the router's choice doesn't reach it.
                    AgentSelection::Specific { agent_id }
                        if crate::flow_models::router_upstream(flow, &node.id) =>
                    {
                        let name = match agent_id.as_str() {
                            "claude" => "Claude",
                            "gemini" => "Gemini",
                            other => other,
                        };
                        chips.push(node_chip(
                            None,
                            trf("Always {0}", &[&name]),
                            Some(ui.warning),
                            z,
                            ui,
                        ));
                    }
                    AgentSelection::FromRouter => {
                        if let Some(class) = cfg
                            .model
                            .as_deref()
                            .and_then(crate::flow_models::class_label)
                        {
                            chips.push(node_chip(None, class, Some(ui.info), z, ui));
                        }
                    }
                    AgentSelection::Specific { .. } => {}
                }
                if cfg.sandbox == SandboxProfile::WorktreeCode && cfg.allow_git_push {
                    chips.push(node_chip(
                        Some(IconName::Branch),
                        "git push",
                        Some(ui.warning),
                        z,
                        ui,
                    ));
                }
                chips.push(node_chip(
                    None,
                    trf("≤ {0} turns", &[&cfg.max_turns.to_string()]),
                    None,
                    z,
                    ui,
                ));
                if !cfg.branches.is_empty() {
                    chips.push(node_chip(
                        Some(IconName::Bolt),
                        tr("AI Router"),
                        Some(ui.accent_text),
                        z,
                        ui,
                    ));
                }
            }
            NodeKind::Approval(cfg) => {
                let autonomous =
                    cfg.mode == ApprovalMode::FullAutonomy && flow.is_full_autonomy_valid();
                if autonomous {
                    chips.push(node_chip(
                        None,
                        tr("Full autonomy"),
                        Some(ui.success),
                        z,
                        ui,
                    ));
                } else {
                    chips.push(node_chip(
                        Some(IconName::Shield),
                        tr("With approval"),
                        Some(ui.warning),
                        z,
                        ui,
                    ));
                    chips.push(node_chip(None, "Flux Remote", None, z, ui));
                }
            }
            NodeKind::PluginAction(cfg) => {
                if cfg.write {
                    let autonomous =
                        cfg.approval == ApprovalMode::FullAutonomy && flow.is_full_autonomy_valid();
                    if autonomous {
                        chips.push(node_chip(
                            None,
                            tr("Full autonomy"),
                            Some(ui.success),
                            z,
                            ui,
                        ));
                    } else {
                        chips.push(node_chip(
                            Some(IconName::Shield),
                            tr("With approval"),
                            Some(ui.warning),
                            z,
                            ui,
                        ));
                    }
                } else {
                    chips.push(node_chip(None, tr("Autonomous"), Some(ui.success), z, ui));
                }
                chips.push(node_chip(None, cfg.tool_name.clone(), None, z, ui));
            }
            NodeKind::FluxOp(op) => match op {
                flux_flow::FluxOpConfig::ProjectCheck { command, .. } => {
                    chips.push(node_chip(None, command.clone(), Some(ui.violet), z, ui));
                }
                flux_flow::FluxOpConfig::GitWorktree {
                    branch_template, ..
                } => {
                    chips.push(node_chip(
                        None,
                        branch_template.clone(),
                        Some(ui.violet),
                        z,
                        ui,
                    ));
                }
                flux_flow::FluxOpConfig::Notify { also_remote, .. } => {
                    chips.push(node_chip(
                        Some(IconName::Bell),
                        tr("Notification"),
                        Some(ui.violet),
                        z,
                        ui,
                    ));
                    if *also_remote {
                        chips.push(node_chip(
                            Some(IconName::Phone),
                            "Flux Remote",
                            Some(ui.cyan),
                            z,
                            ui,
                        ));
                    }
                }
                flux_flow::FluxOpConfig::RouteProjectGroup => {
                    chips.push(node_chip(
                        None,
                        tr("Project routing"),
                        Some(ui.violet),
                        z,
                        ui,
                    ));
                }
            },
        }
        chips
    }

    fn render_empty_canvas_card(
        &self,
        has_empty_flow: bool,
        metrics: super::OverlayMetrics,
        style: UiStyle,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let left_inset = if self.left_menu_open {
            metrics.pulse_left()
        } else {
            metrics.margin
        };
        let bottom_inset = if self.pulse_open {
            metrics.margin + metrics.pulse_h + 56.0
        } else {
            metrics.margin + 56.0
        };
        let card = div()
            .w(px(456.))
            .max_w(gpui::relative(0.9))
            .p_5()
            .flex()
            .flex_col()
            .items_center()
            .gap_3()
            .when(style == UiStyle::Islands, |d| {
                d.rounded(px(RADIUS_XL))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.elevated_border)
                    .shadow(ui::popover_shadow(ui))
                    .child(ui::sheen(ui, RADIUS_XL))
            })
            .when(style == UiStyle::Flat, |d| {
                d.rounded(px(RADIUS_MD))
                    .bg(ui.elevated)
                    .border_1()
                    .border_color(ui.island_border)
            })
            .child(
                div()
                    .size(px(40.))
                    .rounded_full()
                    .bg(ui.accent_soft)
                    .border_1()
                    .border_color(UiColors::tint(ui.accent, 0.36))
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(icon(IconName::Flows, ui.accent_text).size(px(19.))),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_LG))
                    .font_weight(FontWeight::SEMIBOLD)
                    .text_color(ui.foreground)
                    .child(if has_empty_flow {
                        tr("Empty workflow")
                    } else {
                        tr("Automate replies and routine checks")
                    }),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_SM))
                    .text_color(ui.text_muted)
                    .text_center()
                    .child(if has_empty_flow {
                        tr("Add a trigger or block from the sidebar or click “Add block” to start building.")
                    } else {
                        tr("Start from a safe read-only template or create a blank workflow. Every draft waits for your approval until you explicitly enable full autonomy.")
                    }),
            )
            .when(has_empty_flow, |card| {
                let ai_label = trf(
                    "Build with {0}",
                    &[&super::ai_builder::builder_agent_short_name(cx)],
                );
                card.child(
                    div()
                        .mt_1()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .items_center()
                        .gap_2()
                        .child(
                            ui::primary_button("empty-add-block", tr("Add block"), true, ui)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_block_picker(None, window, cx);
                                })),
                        )
                        .child(
                            ui::text_button("empty-ai-builder", ai_label, false, ui)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    cx.stop_propagation();
                                    this.open_ai_builder(window, cx);
                                })),
                        )
                        .child(
                            ui::text_button("empty-open-blocks", tr("Open Blocks"), false, ui)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.left_menu_open = true;
                                    this.left_tab = super::LeftTab::Blocks;
                                    cx.notify();
                                })),
                        ),
                )
            })
            .when(!has_empty_flow, |card| {
                card.child(
                    div()
                        .mt_1()
                        .w_full()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap_2p5()
                        .child(self.empty_template_card(
                            "empty-template-telegram",
                            TemplateKind::TelegramResponder,
                            IconName::Send,
                            ui.cyan,
                            ui,
                            cx,
                        ))
                        .child(self.empty_template_card(
                            "empty-template-tracker",
                            TemplateKind::TrackerSummon,
                            IconName::Bell,
                            ui.amber,
                            ui,
                            cx,
                        )),
                )
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .justify_center()
                        .gap_2()
                        .child(
                            ui::primary_button(
                                "empty-ai-builder-no-flow",
                                trf(
                                    "Build with {0}",
                                    &[&super::ai_builder::builder_agent_short_name(cx)],
                                ),
                                true,
                                ui,
                            )
                            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                            .on_click(cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.open_ai_builder(window, cx);
                            })),
                        )
                        .child(
                            ui::text_button("empty-create-blank", tr("Blank workflow"), false, ui)
                                .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
                                .on_click(cx.listener(|this, _, _, cx| {
                                    cx.stop_propagation();
                                    this.create_blank(cx);
                                })),
                        ),
                )
            });

        div()
            .absolute()
            .top(px(56.))
            .left(px(left_inset))
            // Centered in the visible canvas: clear of the Inspector or the builder chat.
            .right(px(metrics.notice_right() - 8.0))
            .bottom(px(bottom_inset))
            .flex()
            .items_center()
            .justify_center()
            .child(card)
    }

    fn empty_template_card(
        &self,
        id: &'static str,
        kind: TemplateKind,
        glyph: IconName,
        tint: Hsla,
        ui: UiColors,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        div()
            .id(id)
            .w(px(196.))
            .p_3()
            .rounded(px(RADIUS_MD))
            .border_1()
            .border_color(ui.divider)
            .bg(ui.input_background)
            .flex()
            .flex_col()
            .gap_1p5()
            .cursor_pointer()
            .hover(move |s| s.bg(ui.hover).border_color(ui.accent))
            .on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .size(px(24.))
                            .rounded(px(RADIUS_SM))
                            .bg(UiColors::tint(tint, 0.16))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(icon(glyph, tint).size(px(13.))),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .text_size(px(theme::TEXT_SM))
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_color(ui.foreground)
                            .child(kind.title()),
                    ),
            )
            .child(
                div()
                    .text_size(px(theme::TEXT_XS))
                    .text_color(ui.text_muted)
                    .child(kind.subtitle()),
            )
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.create_template(kind, cx);
            }))
    }

    // --- Canvas mouse & gesture handlers ---

    fn start_wire_draw(
        &mut self,
        from_node: NodeId,
        from_port: String,
        from_color: Hsla,
        start_world: Pt,
        cx: &mut Context<Self>,
    ) {
        self.hovered_edge = None;
        self.interaction = Some(CanvasInteraction::WireDraw(WireDraw {
            from_node,
            from_port,
            from_color,
            start_world,
            cursor_world: start_world,
            snap_target: None,
            invalid_target: None,
        }));
        cx.notify();
    }

    fn on_canvas_mouse_down(
        &mut self,
        event: &MouseDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        window.focus(&self.focus_handle);
        self.commit_zone_rename(cx);
        if event.modifiers.shift {
            let vp = self.viewport_bounds.get();
            let local = Pt::new(
                f32::from(event.position.x - vp.origin.x),
                f32::from(event.position.y - vp.origin.y),
            );
            self.start_marquee(local, cx);
            return;
        }
        self.interaction = Some(CanvasInteraction::Pan(super::PanDrag {
            start_window: event.position,
            orig_pan_x: self.camera.pan_x,
            orig_pan_y: self.camera.pan_y,
            moved: false,
        }));
        cx.notify();
    }

    /// Global mouse-move handler mounted on the outer `FlowsView` so dragging nodes, wires, or
    /// catalog blocks stays fluid even when the pointer crosses overlay panels.
    pub(super) fn on_view_mouse_move(
        &mut self,
        event: &MouseMoveEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.interaction.is_some() && event.pressed_button != Some(MouseButton::Left) {
            self.finish_active_interaction(event.position, cx);
            return;
        }

        let vp = self.viewport_bounds.get();
        let local = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );

        if self.update_zone_gesture(event.position) || self.update_marquee(local) {
            cx.notify();
            return;
        }

        match &mut self.interaction {
            Some(CanvasInteraction::Pan(drag)) => {
                let dx = f32::from(event.position.x - drag.start_window.x);
                let dy = f32::from(event.position.y - drag.start_window.y);
                if dx.abs() > 3.0 || dy.abs() > 3.0 {
                    drag.moved = true;
                }
                self.camera.pan_x = drag.orig_pan_x + dx;
                self.camera.pan_y = drag.orig_pan_y + dy;
                cx.notify();
                return;
            }
            Some(CanvasInteraction::NodeDrag(drag)) => {
                let dx = f32::from(event.position.x - drag.start_window.x);
                let dy = f32::from(event.position.y - drag.start_window.y);
                if dx.abs() > 4.0 || dy.abs() > 4.0 {
                    drag.moved = true;
                }
                if drag.moved {
                    let z = self.camera.zoom.max(0.01);
                    drag.current_pos = Pt::new(
                        (drag.orig_pos.x + dx / z).round(),
                        (drag.orig_pos.y + dy / z).round(),
                    );
                    cx.notify();
                }
                return;
            }
            Some(CanvasInteraction::WireDraw(wd)) => {
                let world_pt = self.camera.screen_to_world(local);
                wd.cursor_world = world_pt;
                let from_node = wd.from_node.clone();
                let from_port = wd.from_port.clone();
                let hit_node = self
                    .node_world_rects
                    .borrow()
                    .iter()
                    .rev()
                    .find(|(id, rect)| id != &from_node && rect.padded(16.0).contains(world_pt))
                    .map(|(id, _)| id.clone());
                let mut snap = None;
                let mut invalid = None;
                if let Some(target_id) = hit_node
                    && let Some(flow) = self.current_flow(cx)
                {
                    match can_connect(&flow, &from_node, &from_port, &target_id) {
                        Ok(()) => snap = Some(target_id),
                        Err(reason) => invalid = Some((target_id, reason)),
                    }
                }
                if let Some(CanvasInteraction::WireDraw(wd)) = &mut self.interaction {
                    wd.snap_target = snap;
                    wd.invalid_target = invalid;
                }
                cx.notify();
                return;
            }
            Some(CanvasInteraction::CatalogDrag(drag)) => {
                let dx = f32::from(event.position.x - drag.start_window.x);
                let dy = f32::from(event.position.y - drag.start_window.y);
                if dx.abs() > 6.0 || dy.abs() > 6.0 {
                    drag.moved = true;
                }
                drag.cursor_window = event.position;
                if drag.moved {
                    cx.notify();
                }
                return;
            }
            Some(
                CanvasInteraction::ZoneDrag(_)
                | CanvasInteraction::ZoneResize(_)
                | CanvasInteraction::Marquee(_),
            ) => return,
            None => {}
        }

        // Ignore wire hover while Block Picker modal is open or pointer is over any overlay panel.
        if self.picker_open || self.point_over_overlay(local, cx) {
            if self.hovered_edge.is_some() {
                self.hovered_edge = None;
                cx.notify();
            }
            return;
        }

        // Keep hovered_edge sticky while cursor moves across its midpoint `+` / `×` buttons.
        if let Some((edge_id, action_rect)) = self.hovered_wire_actions_rect.borrow().as_ref()
            && action_rect.contains(local)
        {
            if self.hovered_edge.as_ref() != Some(edge_id) {
                self.hovered_edge = Some(edge_id.clone());
                cx.notify();
            }
            return;
        }

        // Two-stage hover hit-test against visible wires (AABB → Bezier distance),
        // skipping wires concealed underneath a visible node card.
        let over_node = self
            .node_hit_rects
            .borrow()
            .iter()
            .any(|r| r.contains(local));
        let threshold = (11.0 * self.camera.zoom).clamp(8.0, 15.0);
        let hit = if over_node {
            None
        } else {
            let cache = self.wire_hit_cache.borrow();
            cache
                .iter()
                .filter_map(|(id, cubic)| cubic.hit_test(local, threshold).map(|d| (id, d)))
                .min_by(|a, b| a.1.total_cmp(&b.1))
                .map(|(id, _)| id.clone())
        };
        if hit != self.hovered_edge {
            self.hovered_edge = hit;
            cx.notify();
        }
    }

    pub(super) fn on_view_mouse_up(
        &mut self,
        event: &MouseUpEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.finish_active_interaction(event.position, cx);
    }

    fn finish_active_interaction(
        &mut self,
        window_pos: gpui::Point<Pixels>,
        cx: &mut Context<Self>,
    ) {
        let Some(interaction) = self.interaction.take() else {
            return;
        };
        match interaction {
            CanvasInteraction::Pan(drag) => {
                if !drag.moved {
                    self.selected_zone = None;
                    if self.inspector_open {
                        self.close_inspector_commit(cx);
                    }
                }
                cx.notify();
            }
            CanvasInteraction::NodeDrag(drag) => {
                if drag.moved && !drag.companions.is_empty() {
                    let (dx, dy) = (
                        drag.current_pos.x - drag.orig_pos.x,
                        drag.current_pos.y - drag.orig_pos.y,
                    );
                    let mut moves = vec![(drag.node_id, drag.current_pos)];
                    moves.extend(
                        drag.companions
                            .into_iter()
                            .map(|(id, orig)| (id, Pt::new(orig.x + dx, orig.y + dy))),
                    );
                    self.commit_nodes_move(moves, cx);
                } else if drag.moved {
                    self.commit_node_move(drag.node_id, drag.current_pos, cx);
                } else {
                    self.select_node(drag.node_id, true, cx);
                }
            }
            CanvasInteraction::WireDraw(wd) => {
                if let Some(target) = wd.snap_target {
                    self.connect_ports(wd.from_node, wd.from_port, target, cx);
                } else if let Some((_, reason)) = wd.invalid_target {
                    self.show_connect_reject_notice(reason, cx);
                } else {
                    cx.notify();
                }
            }
            CanvasInteraction::ZoneDrag(drag) => self.finish_zone_drag(drag, cx),
            CanvasInteraction::ZoneResize(resize) => self.finish_zone_resize(resize, cx),
            CanvasInteraction::Marquee(marquee) => self.finish_marquee(marquee, cx),
            CanvasInteraction::CatalogDrag(drag) => {
                if !drag.moved {
                    self.spawn_catalog_item(&drag.item_id, None, None, cx);
                } else {
                    let vp = self.viewport_bounds.get();
                    let local = Pt::new(
                        f32::from(window_pos.x - vp.origin.x),
                        f32::from(window_pos.y - vp.origin.y),
                    );
                    let vw = f32::from(vp.size.width);
                    let vh = f32::from(vp.size.height);
                    if local.x >= 0.0
                        && local.x <= vw
                        && local.y >= 0.0
                        && local.y <= vh
                        && !self.point_over_overlay(local, cx)
                    {
                        let world = self.camera.screen_to_world(local);
                        let drop_pos = Pt::new(
                            (world.x - NODE_WIDTH * 0.5).round(),
                            (world.y - 48.0).round(),
                        );
                        self.spawn_catalog_item(&drag.item_id, Some(drop_pos), None, cx);
                    } else {
                        cx.notify();
                    }
                }
            }
        }
    }

    fn on_canvas_wheel(
        &mut self,
        event: &ScrollWheelEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        let vp = self.viewport_bounds.get();
        let cursor = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );
        let zoom_gesture = event.modifiers.secondary()
            || event.modifiers.control
            || matches!(event.delta, ScrollDelta::Lines(_));
        if zoom_gesture {
            let dy = f32::from(event.delta.pixel_delta(px(28.0)).y).clamp(-80.0, 80.0);
            if dy.abs() < 0.01 {
                return;
            }
            let factor = (1.0 + dy * 0.0025).clamp(0.84, 1.18);
            self.camera.zoom_around(cursor, self.camera.zoom * factor);
        } else {
            let delta = event.delta.pixel_delta(px(20.0));
            self.camera.pan_x += f32::from(delta.x);
            self.camera.pan_y += f32::from(delta.y);
        }
        cx.notify();
    }

    fn on_canvas_pinch(
        &mut self,
        event: &PinchEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.stop_propagation();
        if !event.delta.is_finite() || event.delta == 0.0 {
            return;
        }
        let vp = self.viewport_bounds.get();
        let cursor = Pt::new(
            f32::from(event.position.x - vp.origin.x),
            f32::from(event.position.y - vp.origin.y),
        );
        let factor = (1.0 + event.delta).clamp(0.5, 2.0);
        self.camera.zoom_around(cursor, self.camera.zoom * factor);
        cx.notify();
    }
}

struct AgentLiveStripInfo {
    label: String,
    working: bool,
    chat_target: Option<AgentStepSession>,
}

fn short_agent_name(id: &str, full_name: &str) -> String {
    match id {
        "claude" => "Claude".to_string(),
        "gemini" => "Gemini".to_string(),
        _ => full_name.to_string(),
    }
}

fn node_chip(
    glyph: Option<IconName>,
    text: impl Into<SharedString>,
    tone: Option<Hsla>,
    z: f32,
    ui: UiColors,
) -> AnyElement {
    let font_px = 10.5 * z;
    let icon_px = 11.0 * z;
    let (bg, border, fg) = match tone {
        Some(col) => (UiColors::tint(col, 0.13), UiColors::tint(col, 0.34), col),
        None => (ui.hover, ui.divider, ui.text_muted),
    };
    div()
        .max_w_full()
        .min_w_0()
        .overflow_hidden()
        .px(px(6.0 * z))
        .py(px(2.0 * z))
        .rounded(px((5.0 * z).clamp(3.0, 8.0)))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .gap(px(4.0 * z))
        .text_size(px(font_px))
        .text_color(fg)
        .children(glyph.map(|g| icon(g, fg).size(px(icon_px)).flex_none()))
        .child(div().min_w_0().truncate().child(text.into()))
        .into_any_element()
}

fn render_trace_pill(badge: &NodeTraceBadge, z: f32, ui: UiColors) -> Div {
    let (bg, border, fg) = match badge.state {
        LiveNodeState::Running => (ui.accent, ui.accent, ui.on_accent),
        LiveNodeState::Done { .. } => (
            mix_opaque(ui.elevated, ui.success, 0.22),
            UiColors::tint(ui.success, 0.60),
            ui.success,
        ),
        LiveNodeState::WaitingApproval | LiveNodeState::Paused => (
            mix_opaque(ui.elevated, ui.warning, 0.22),
            UiColors::tint(ui.warning, 0.70),
            ui.warning,
        ),
        LiveNodeState::Rejected | LiveNodeState::Failed => (
            mix_opaque(ui.elevated, ui.error, 0.22),
            UiColors::tint(ui.error, 0.70),
            ui.error,
        ),
    };
    let h = (20.0 * z).clamp(13.0, 26.0);
    let font_px = (10.0 * z).clamp(6.5, 13.5);
    div()
        .absolute()
        .top(px(-h * 0.55))
        .right(px(10.0 * z))
        .h(px(h))
        .px(px((7.0 * z).clamp(4.0, 10.0)))
        .rounded(px(h * 0.5))
        .bg(bg)
        .border_1()
        .border_color(border)
        .flex()
        .items_center()
        .text_size(px(font_px))
        .font_weight(FontWeight::SEMIBOLD)
        .text_color(fg)
        .whitespace_nowrap()
        .child(badge.label.clone())
}

/// Paints the dot grid, dashed semantic zones, gradient cubic Bezier wires, temporary drag wire,
/// and optional live run pulse.
#[allow(clippy::too_many_arguments)]
fn paint_canvas_scene(
    bounds: Bounds<Pixels>,
    bg: Hsla,
    is_light: bool,
    ui: UiColors,
    camera: CanvasCamera,
    zones: &[PaintedZone],
    wires: &[PaintedWire],
    temp_wire: Option<TempPaintedWire>,
    has_trace: bool,
    pulse_phase: Option<f32>,
    window: &mut Window,
) {
    let ox = f32::from(bounds.origin.x);
    let oy = f32::from(bounds.origin.y);
    let vw = f32::from(bounds.size.width);
    let vh = f32::from(bounds.size.height);
    if vw <= 1.0 || vh <= 1.0 {
        return;
    }

    // 1. Subtle ambient dot grid anchored to world coordinates (power-of-two spacing cap keeps
    //    quad count low even on large HiDPI displays when zoomed out).
    let mut step = (28.0 * camera.zoom).max(2.0);
    while step < 22.0 {
        step *= 2.0;
    }
    let dot_size = (1.8 * camera.zoom).clamp(1.2, 2.6);
    let dot_alpha = if is_light { 0.22 } else { 0.16 };
    let dot_color = UiColors::tint(ui.text_muted, dot_alpha);
    let start_x = camera.pan_x.rem_euclid(step);
    let start_y = camera.pan_y.rem_euclid(step);
    let mut y = start_y;
    while y < vh {
        let mut x = start_x;
        while x < vw {
            window.paint_quad(fill(
                Bounds::new(
                    point(px(ox + x - dot_size * 0.5), px(oy + y - dot_size * 0.5)),
                    size(px(dot_size), px(dot_size)),
                ),
                dot_color,
            ));
            x += step;
        }
        y += step;
    }

    // 2. Semantic zone backdrops + dashed rounded borders.
    let zone_fill_alpha = if is_light { 0.055 } else { 0.035 };
    let zone_border_alpha = if is_light { 0.28 } else { 0.22 };
    let zone_radius = (16.0 * camera.zoom).clamp(6.0, 24.0);
    for zone in zones {
        let zx = ox + zone.rect.min_x;
        let zy = oy + zone.rect.min_y;
        let zw = zone.rect.width();
        let zh = zone.rect.height();
        if zw < 8.0 || zh < 8.0 {
            continue;
        }
        let mut quad = fill(
            Bounds::new(point(px(zx), px(zy)), size(px(zw), px(zh))),
            UiColors::tint(zone.color, zone_fill_alpha),
        );
        quad.corner_radii = Corners::all(px(zone_radius));
        window.paint_quad(quad);

        let dash_on = (6.0 * camera.zoom).clamp(3.0, 10.0);
        let dash_off = (5.0 * camera.zoom).clamp(2.5, 8.0);
        // A selected group gets a stronger accent border (`groups.rs`).
        let (stroke_w, border) = if zone.selected {
            (1.6, UiColors::tint(ui.accent, 0.9))
        } else {
            (1.0, UiColors::tint(zone.color, zone_border_alpha))
        };
        if let Some(border_path) =
            build_rounded_rect_stroke(zx, zy, zw, zh, zone_radius, stroke_w, &[dash_on, dash_off])
        {
            window.paint_path(border_path, border);
        }
    }

    // 3. Gradient cubic Bezier wires (`PathBuilder::cubic_bezier_to` + `linear_gradient`).
    let halo_color = UiColors::tint(bg, if is_light { 0.85 } else { 0.72 });
    for wire in wires {
        let p0 = point(px(ox + wire.cubic.p0.x), px(oy + wire.cubic.p0.y));
        let c1 = point(px(ox + wire.cubic.c1.x), px(oy + wire.cubic.c1.y));
        let c2 = point(px(ox + wire.cubic.c2.x), px(oy + wire.cubic.c2.y));
        let p3 = point(px(ox + wire.cubic.p3.x), px(oy + wire.cubic.p3.y));

        // Subtle casing halo under the wire so crossing curves stay readable.
        let mut halo = PathBuilder::stroke(px((5.2 * camera.zoom).clamp(3.0, 8.0)));
        halo.move_to(p0);
        halo.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = halo.build() {
            window.paint_path(path, halo_color);
        }

        let dimmed = has_trace && !wire.traced && !wire.hovered;
        let alpha = if dimmed { 0.22 } else { 1.0 };
        let c_from = UiColors::tint(wire.from_color, alpha);
        let c_to = UiColors::tint(wire.to_color, alpha);
        let angle = wire.cubic.gradient_angle_deg();

        if wire.traced {
            let mut glow = PathBuilder::stroke(px((6.5 * camera.zoom).clamp(4.0, 10.0)));
            glow.move_to(p0);
            glow.cubic_bezier_to(p3, c1, c2);
            if let Ok(path) = glow.build() {
                window.paint_path(
                    path,
                    linear_gradient(
                        angle,
                        linear_color_stop(UiColors::tint(wire.from_color, 0.24), 0.0),
                        linear_color_stop(UiColors::tint(wire.to_color, 0.24), 1.0),
                    ),
                );
            }
        }

        let width = if wire.traced || wire.hovered {
            (3.2 * camera.zoom).clamp(1.8, 5.0)
        } else {
            (2.2 * camera.zoom).clamp(1.3, 3.6)
        };
        let mut stroke = PathBuilder::stroke(px(width));
        stroke.move_to(p0);
        stroke.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = stroke.build() {
            window.paint_path(
                path,
                linear_gradient(
                    angle,
                    linear_color_stop(c_from, 0.0),
                    linear_color_stop(c_to, 1.0),
                ),
            );
        }

        // Animated pulse beads ONLY while a live/dry run is active.
        if let Some(phase) = pulse_phase
            && wire.traced
        {
            for offset in [0.0_f32, 0.5_f32] {
                let t = (phase + offset).fract();
                let pt = wire.cubic.point_at(t);
                let glow_r = (6.0 * camera.zoom).clamp(3.5, 9.0);
                let core_r = (3.0 * camera.zoom).clamp(2.0, 5.0);
                let mut halo_q = fill(
                    Bounds::new(
                        point(px(ox + pt.x - glow_r), px(oy + pt.y - glow_r)),
                        size(px(glow_r * 2.0), px(glow_r * 2.0)),
                    ),
                    UiColors::tint(wire.to_color, 0.38),
                );
                halo_q.corner_radii = Corners::all(px(glow_r));
                window.paint_quad(halo_q);

                let mut core_q = fill(
                    Bounds::new(
                        point(px(ox + pt.x - core_r), px(oy + pt.y - core_r)),
                        size(px(core_r * 2.0), px(core_r * 2.0)),
                    ),
                    ui.on_accent,
                );
                core_q.corner_radii = Corners::all(px(core_r));
                window.paint_quad(core_q);
            }
        }
    }

    // 4. Temporary dashed cubic Bezier wire while the user drags from an output port.
    if let Some(tw) = temp_wire {
        let p0 = point(px(ox + tw.cubic.p0.x), px(oy + tw.cubic.p0.y));
        let c1 = point(px(ox + tw.cubic.c1.x), px(oy + tw.cubic.c1.y));
        let c2 = point(px(ox + tw.cubic.c2.x), px(oy + tw.cubic.c2.y));
        let p3 = point(px(ox + tw.cubic.p3.x), px(oy + tw.cubic.p3.y));
        let width = (2.6 * camera.zoom).clamp(1.6, 4.0);
        let mut pb = if tw.snapped && !tw.invalid {
            PathBuilder::stroke(px(width))
        } else {
            let dash = (7.0 * camera.zoom).clamp(4.0, 10.0);
            let gap = (4.5 * camera.zoom).clamp(3.0, 7.0);
            PathBuilder::stroke(px(width)).dash_array(&[px(dash), px(gap)])
        };
        pb.move_to(p0);
        pb.cubic_bezier_to(p3, c1, c2);
        if let Ok(path) = pb.build() {
            window.paint_path(path, tw.color);
        }
        let tip_r = (4.5 * camera.zoom).clamp(3.0, 7.0);
        let mut tip = fill(
            Bounds::new(
                point(
                    px(ox + tw.cubic.p3.x - tip_r),
                    px(oy + tw.cubic.p3.y - tip_r),
                ),
                size(px(tip_r * 2.0), px(tip_r * 2.0)),
            ),
            tw.color,
        );
        tip.corner_radii = Corners::all(px(tip_r));
        window.paint_quad(tip);
    }
}

fn build_rounded_rect_stroke(
    x: f32,
    y: f32,
    w: f32,
    h: f32,
    radius: f32,
    stroke_w: f32,
    dash: &[f32],
) -> Option<gpui::Path<Pixels>> {
    let r = radius.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::stroke(px(stroke_w)).dash_array(&[px(dash[0]), px(dash[1])]);
    pb.move_to(point(px(x + r), px(y)));
    pb.line_to(point(px(x + w - r), px(y)));
    pb.curve_to(point(px(x + w), px(y + r)), point(px(x + w), px(y)));
    pb.line_to(point(px(x + w), px(y + h - r)));
    pb.curve_to(point(px(x + w - r), px(y + h)), point(px(x + w), px(y + h)));
    pb.line_to(point(px(x + r), px(y + h)));
    pb.curve_to(point(px(x), px(y + h - r)), point(px(x), px(y + h)));
    pb.line_to(point(px(x), px(y + r)));
    pb.curve_to(point(px(x + r), px(y)), point(px(x), px(y)));
    pb.close();
    pb.build().ok()
}

fn format_timer_chip_label(trigger_id: &str, settings: &serde_json::Value) -> String {
    if trigger_id == flux_flow::TIMER_CRON_TRIGGER {
        let expr = settings
            .get("cron")
            .and_then(serde_json::Value::as_str)
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .unwrap_or("0 9 * * 1-5");
        return expr.to_string();
    }
    let mins = settings
        .get("interval_mins")
        .and_then(serde_json::Value::as_u64)
        .filter(|&m| m > 0)
        .unwrap_or(60);
    if mins.is_multiple_of(60) {
        trf("Every {0} h", &[&(mins / 60).to_string()])
    } else {
        trf("Every {0} min", &[&mins.to_string()])
    }
}
